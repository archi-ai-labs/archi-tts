//! The VieNeu phoneme tokenizer (`onnx_update/tokenizer.json`), as Hugging Face `tokenizers`
//! runs it for `encode(text, add_special_tokens=False)`:
//!
//! 1. added tokens (`<|emotion_1|>` …, all `normalized: false`) are cut out of the raw text first,
//!    longest match wins;
//! 2. every other span is NFC-normalized, split by the pre-tokenizer regex (`Split`, `Isolated`),
//!    and each piece mapped byte by byte to GPT-2's printable byte alphabet (`ByteLevel`,
//!    `use_regex: false`, no prefix space);
//! 3. byte-level BPE on each piece: start from single characters (unknown ones become `<|unk|>`,
//!    not fused), then repeatedly merge the adjacent pair with the lowest merge rank, leftmost
//!    first, until no pair has a rank.
//!
//! The post-processor (`ByteLevel`, `trim_offsets: false`) only touches offsets, never ids.

use std::collections::HashMap;

use fancy_regex::Regex;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

pub struct Tokenizer {
    vocab: HashMap<String, u32>,
    /// (left id, right id) → (rank, merged id)
    merges: HashMap<(u32, u32), (u32, u32)>,
    added: Vec<(String, u32)>,
    unk: u32,
    split: Regex,
    byte_char: [char; 256],
}

/// GPT-2's bytes_to_unicode: printable bytes map to themselves, the rest to U+0100 onward.
fn bytes_to_unicode() -> [char; 256] {
    let mut out = ['\0'; 256];
    let mut n = 0u32;
    for b in 0..256u32 {
        let printable = (33..=126).contains(&b) || (161..=172).contains(&b) || (174..=255).contains(&b);
        out[b as usize] = if printable {
            char::from_u32(b).unwrap()
        } else {
            n += 1;
            char::from_u32(255 + n).unwrap()
        };
    }
    out
}

impl Tokenizer {
    pub fn from_file(path: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
        let j: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let model = &j["model"];
        if model["type"] != "BPE" || model["byte_fallback"] == true || model["fuse_unk"] == true {
            return Err("tokenizer: only plain byte-level BPE is supported".into());
        }
        let vocab: HashMap<String, u32> = model["vocab"]
            .as_object()
            .ok_or("tokenizer: no vocab")?
            .iter()
            .map(|(k, v)| (k.clone(), v.as_u64().unwrap() as u32))
            .collect();
        let mut merges = HashMap::new();
        for (rank, m) in model["merges"].as_array().ok_or("tokenizer: no merges")?.iter().enumerate() {
            // Merges come as ["a", "b"] (newer files) or "a b" (older ones).
            let (a, b) = match m {
                Value::Array(p) => (p[0].as_str().unwrap().to_string(), p[1].as_str().unwrap().to_string()),
                Value::String(s) => {
                    let (a, b) = s.split_once(' ').ok_or("tokenizer: bad merge")?;
                    (a.to_string(), b.to_string())
                }
                _ => return Err("tokenizer: bad merge".into()),
            };
            let merged = vocab[&format!("{a}{b}")];
            merges.insert((vocab[&a], vocab[&b]), (rank as u32, merged));
        }
        let mut added: Vec<(String, u32)> = j["added_tokens"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .map(|t| (t["content"].as_str().unwrap().to_string(), t["id"].as_u64().unwrap() as u32))
            .collect();
        added.sort_by(|a, b| b.0.len().cmp(&a.0.len())); // longest first
        let unk = vocab[model["unk_token"].as_str().ok_or("tokenizer: no unk")?];

        let pre = &j["pre_tokenizer"];
        let split_pat = pre["pretokenizers"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["type"] == "Split"))
            .and_then(|p| p["pattern"]["Regex"].as_str())
            .ok_or("tokenizer: expected a Split pre-tokenizer")?;
        Ok(Tokenizer { vocab, merges, added, unk, split: Regex::new(split_pat)?, byte_char: bytes_to_unicode() })
    }

    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut ids = Vec::new();
        let mut rest = text;
        let mut plain_start = 0;
        let mut i = 0;
        // 1. Cut out added tokens.
        while i < rest.len() {
            if let Some((tok, id)) = self.added.iter().find(|(t, _)| rest[i..].starts_with(t.as_str())) {
                self.encode_plain(&rest[plain_start..i], &mut ids);
                ids.push(*id);
                rest = &rest[i + tok.len()..];
                i = 0;
                plain_start = 0;
                continue;
            }
            i += rest[i..].chars().next().unwrap().len_utf8();
        }
        self.encode_plain(&rest[plain_start..], &mut ids);
        ids
    }

    fn encode_plain(&self, text: &str, ids: &mut Vec<u32>) {
        if text.is_empty() {
            return;
        }
        let normalized: String = text.nfc().collect();
        // 2. Split (Isolated): matches and the gaps between them are both pieces.
        let mut last = 0;
        for m in self.split.find_iter(&normalized) {
            let m = m.expect("pre-tokenizer regex");
            if m.start() > last {
                self.bpe(&normalized[last..m.start()], ids);
            }
            self.bpe(m.as_str(), ids);
            last = m.end();
        }
        if last < normalized.len() {
            self.bpe(&normalized[last..], ids);
        }
    }

    /// 3. Byte-level BPE on one piece.
    fn bpe(&self, piece: &str, ids: &mut Vec<u32>) {
        if piece.is_empty() {
            return;
        }
        let mut word: Vec<u32> = piece
            .bytes()
            .map(|b| {
                let mut buf = [0u8; 4];
                *self.vocab.get(self.byte_char[b as usize].encode_utf8(&mut buf) as &str).unwrap_or(&self.unk)
            })
            .collect();
        loop {
            let best = word
                .windows(2)
                .enumerate()
                .filter_map(|(pos, w)| self.merges.get(&(w[0], w[1])).map(|&(rank, id)| (rank, pos, id)))
                .min();
            let Some((_, pos, id)) = best else { break };
            word[pos] = id;
            word.remove(pos + 1);
        }
        ids.extend(word);
    }
}
