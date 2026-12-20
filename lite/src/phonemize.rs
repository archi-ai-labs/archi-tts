//! Text → phonemes, as vieneu_utils/phonemize_text.py `phonemize_text_with_emotions` does it:
//! sea-g2p's Vietnamese normalizer (punctuation normalized) and G2P engine, with the inline
//! non-verbal cues [cười] / [thở dài] / [hắng giọng] (or [chuckle] / [sigh] / [clear throat], or an
//! explicit <|emotion_k|>) kept as emotion tokens instead of being spelled out.

use regex::Regex;
use sea_g2p_rs::g2p::G2PEngine;
use sea_g2p_rs::lang::vi::Normalizer;
use sea_g2p_rs::punc::apply_punc_norm;

/// Python's str.isspace: Unicode White_Space plus the four ASCII separators \x1c–\x1f.
pub fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's str.strip() with no argument.
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(py_space)
}

pub struct Phonemizer {
    normalizer: Normalizer,
    g2p: G2PEngine,
    split: Regex,
}

/// Punctuation that attaches to the preceding emotion token (no space), as in the training phones.
const ATTACHING_PUNCT: &str = ".,!?;:…)]}\"'’”";

fn emotion_k(inner: &str) -> Option<u32> {
    match inner {
        "chuckle" | "cười" | "cuoi" => Some(1),
        "sigh" | "thở dài" | "tho dai" => Some(2),
        "clear throat" | "hắng giọng" | "hang giong" => Some(3),
        _ => None,
    }
}

/// `_emotion_tag_token`: a `[tag]` or `<|emotion_k|>` span → its `<|emotion_k|>` form, or None for
/// an unknown bracketed span (read as ordinary text).
fn emotion_token(tag: &str) -> Option<String> {
    let t = tag.trim();
    if t.starts_with("<|") {
        return Some(t.to_string());
    }
    let inner = t[1..t.len() - 1].trim().to_lowercase();
    emotion_k(&inner).map(|k| format!("<|emotion_{k}|>"))
}

impl Phonemizer {
    /// `dict_path`: sea-g2p's `sea_g2p.bin` (the phoneme dictionary, memory-mapped).
    pub fn new(dict_path: &str) -> std::io::Result<Self> {
        Ok(Phonemizer {
            normalizer: Normalizer::new("vi", Some(dict_path)),
            g2p: G2PEngine::new(dict_path)?,
            split: Regex::new(r"(\[[^\]]+\]|<\|emotion_\d+\|>)").unwrap(),
        })
    }

    /// `SEAPipeline("vi").run(text, punc_norm)`: normalize, then phonemize.
    pub fn phonemize_plain(&self, text: &str, punc_norm: bool) -> String {
        if text.is_empty() {
            return String::new();
        }
        let normalized = self.normalizer.normalize(text, punc_norm);
        self.g2p.phonemize(&normalized)
    }

    /// re.split with one capturing group: text, tag, text, tag, …, text.
    fn split_cues<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let mut parts: Vec<&str> = Vec::new();
        let mut last = 0;
        for m in self.split.find_iter(text) {
            parts.push(&text[last..m.start()]);
            parts.push(m.as_str());
            last = m.end();
        }
        parts.push(&text[last..]);
        parts
    }

    /// One sentence, normalized without punc_norm, for chunking (`_normalized_sentences_by_para`):
    /// with `keep_cues`, `_normalize_sentence_keep_cues` (known cues become `<|emotion_k|>`,
    /// unknown bracketed spans stay as written), else plain `normalize(s, punc_norm=False)`.
    pub fn normalize_sentence(&self, s: &str, keep_cues: bool) -> String {
        if !keep_cues || (!s.contains('[') && !s.contains("<|emotion_")) {
            return self.normalizer.normalize(s, false);
        }
        let mut parts: Vec<String> = Vec::new();
        for (i, part) in self.split_cues(s).into_iter().enumerate() {
            if i % 2 == 1 {
                parts.push(emotion_token(part).unwrap_or_else(|| part.to_string()));
            } else if !py_strip(part).is_empty() {
                parts.push(self.normalizer.normalize(part, false));
            }
        }
        parts.retain(|p| !p.is_empty());
        parts.join(" ")
    }

    /// `phonemize_text_with_emotions`.
    pub fn phonemize(&self, text: &str) -> String {
        if !text.contains('[') && !text.contains("<|emotion_") {
            return self.phonemize_plain(text, true);
        }
        let parts = self.split_cues(text);

        let mut out = String::new();
        for (i, part) in parts.iter().enumerate() {
            let token = if i % 2 == 1 { emotion_token(part) } else { None };
            if let Some(tok) = token {
                if out.is_empty() {
                    out = tok;
                } else {
                    out.push(' ');
                    out.push_str(&tok);
                }
                continue;
            }
            // Fragments between emotion tokens: no punc_norm, so no "." lands mid-sentence.
            let ph = if !part.is_empty() && !part.trim().is_empty() { self.phonemize_plain(part, false) } else { String::new() };
            if ph.is_empty() {
                continue;
            }
            if out.is_empty() {
                out = ph;
            } else if ATTACHING_PUNCT.contains(ph.chars().next().unwrap()) {
                out.push_str(&ph);
            } else {
                out.push(' ');
                out.push_str(&ph);
            }
        }
        apply_punc_norm(&out)
    }
}
