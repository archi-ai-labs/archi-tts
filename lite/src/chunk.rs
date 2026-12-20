//! Long text → chunks the model reads one at a time, plus the kind of pause after each:
//! vieneu_utils.phonemize_text.normalize_to_chunks_v3_with_gaps and the core_utils helpers it
//! calls (split_into_sentences, pack_sentences_into_chunks, _split_long_part, _balanced_cut,
//! _classify_gap, _merge_short_chunks).
//!
//! Order, as in Python: split paragraphs at newlines, split sentences on the RAW text (quote and
//! bracket aware, since the normalizer drops brackets), normalize each sentence without punc_norm,
//! pack sentences into chunks by NORMALIZED length, punc_norm each chunk, classify the gaps again,
//! merge chunks shorter than 20 characters into a neighbour.
//!
//! Lengths are Python `len()`: characters, not bytes.

use std::sync::LazyLock;

use regex::Regex;
use sea_g2p_rs::punc::apply_punc_norm;

use crate::phonemize::{Phonemizer, py_space, py_strip};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Para,
    Sentence,
    Minor,
}

impl Gap {
    pub fn name(self) -> &'static str {
        match self {
            Gap::Para => "para",
            Gap::Sentence => "sentence",
            Gap::Minor => "minor",
        }
    }
    /// V3_GAP_SILENCE: the least pause, in seconds, heard between two chunks.
    pub fn seconds(self) -> f64 {
        match self {
            Gap::Para => 0.70,
            Gap::Sentence => 0.50,
            Gap::Minor => 0.30,
        }
    }
}

pub const MAX_CHARS: usize = 256;
pub const MIN_CHUNK_CHARS: usize = 20;
const CHUNK_TAIL_SLACK: usize = 15;

static TOKEN_KEEP_EN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<en>.*?</en>|\S+").unwrap());
static EMOTION_TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\|emotion_\d+\|>").unwrap());

fn clen(s: &str) -> usize {
    s.chars().count()
}

// ── sentences ────────────────────────────────────────────────────────────────────────────

fn closer_of(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '“' => '”',
        '‘' => '’',
        '«' => '»',
        '‹' => '›',
        '「' => '」',
        '『' => '』',
        _ => return None,
    })
}
fn is_opener(c: char) -> bool {
    closer_of(c).is_some()
}
fn is_closer(c: char) -> bool {
    ")]}”’»›」』".contains(c)
}
fn is_sent_end(c: char) -> bool {
    ".!?…".contains(c)
}
fn is_trailing_close(c: char) -> bool {
    is_closer(c) || "\"'’”".contains(c)
}

/// `_scan_sentences`: cut at `.!?…` outside brackets and quotes, when followed by space or end.
fn scan_sentences(text: &[char], quote_aware: bool) -> (Vec<String>, bool) {
    let n = text.len();
    let mut out: Vec<String> = Vec::new();
    let (mut start, mut i, mut depth, mut in_quote) = (0, 0, 0usize, false);
    while i < n {
        let ch = text[i];
        if quote_aware && ch == '"' {
            in_quote = !in_quote;
        } else if quote_aware && is_opener(ch) {
            depth += 1;
        } else if quote_aware && is_closer(ch) {
            depth = depth.saturating_sub(1);
        } else if is_sent_end(ch) && depth == 0 && !in_quote {
            let mut j = i + 1;
            while j < n && is_sent_end(text[j]) {
                j += 1;
            }
            while j < n && is_trailing_close(text[j]) {
                j += 1;
            }
            if j >= n || py_space(text[j]) {
                out.push(text[start..j].iter().collect());
                start = j;
                i = j;
                continue;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    if start < n {
        out.push(text[start..].iter().collect());
    }
    let out = out.iter().map(|s| py_strip(s).to_string()).filter(|s| !s.is_empty()).collect();
    (out, depth == 0 && !in_quote)
}

/// `split_into_sentences`: quote aware, unless the brackets do not balance.
pub fn split_into_sentences(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let (s, balanced) = scan_sentences(&chars, true);
    if balanced { s } else { scan_sentences(&chars, false).0 }
}

// ── packing ──────────────────────────────────────────────────────────────────────────────

fn conn_key(token: &str) -> String {
    token.trim_matches(|c| "\"'“”‘’()[]«»…".contains(c)).to_lowercase()
}
fn is_conn_word(k: &str) -> bool {
    matches!(k, "và" | "nhưng" | "hoặc" | "song" | "rồi" | "nên" | "vì" | "nếu" | "khi" | "để" | "do" | "bởi")
}
fn is_conn_pair(a: &str, b: &str) -> bool {
    matches!(
        (a, b),
        ("sau", "khi")
            | ("trước", "khi")
            | ("trong", "khi")
            | ("mỗi", "khi")
            | ("đến", "khi")
            | ("tới", "khi")
            | ("cho", "nên")
            | ("cho", "đến")
            | ("bởi", "vì")
            | ("nếu", "như")
            | ("tuy", "nhiên")
            | ("thế", "nhưng")
            | ("vì", "vậy")
            | ("vì", "thế")
            | ("do", "đó")
            | ("sau", "đó")
    )
}
fn is_number_word(token: &str) -> bool {
    let k = conn_key(token);
    const WORDS: &[&str] = &[
        "không", "một", "mốt", "hai", "ba", "bốn", "tư", "năm", "lăm", "sáu", "bảy", "tám", "chín", "mười", "mươi",
        "trăm", "nghìn", "ngàn", "triệu", "tỷ", "tỉ", "linh", "lẻ", "phẩy", "chấm",
    ];
    WORDS.contains(&k.as_str()) || (!k.is_empty() && k.chars().all(|c| c.is_numeric()))
}

fn tail_slack(max_chars: usize) -> usize {
    CHUNK_TAIL_SLACK.min(max_chars / 8)
}

/// `_fits`: does `add_len` more characters (after one space) still fit, the slack included.
fn fits(cur_len: usize, add_len: usize, max_chars: usize) -> bool {
    let total = if cur_len > 0 { cur_len + 1 + add_len } else { add_len };
    let slack = tail_slack(max_chars);
    total <= max_chars || (add_len <= slack && total <= max_chars + slack)
}

fn span_len(words: &[String], start: usize, end: usize) -> usize {
    if end <= start {
        return 0;
    }
    words[start..end].iter().map(|w| clen(w)).sum::<usize>() + (end - start - 1)
}

/// `_balanced_cut`
fn balanced_cut(words: &[String], start: usize, target: f64, max_chars: usize, min_left: usize) -> usize {
    let mut best_nat: Option<(f64, usize)> = None;
    let mut best_plain: Option<(f64, usize)> = None;
    let mut end_cap = start + 1;
    for j in start + 1..words.len() {
        let left = span_len(words, start, j);
        if left > max_chars {
            break;
        }
        end_cap = j;
        let (key, prev) = (conn_key(&words[j]), conn_key(&words[j - 1]));
        let nxt = if j + 1 < words.len() { conn_key(&words[j + 1]) } else { String::new() };
        let d = (left as f64 - target).abs();
        let inside_pair = is_conn_pair(&prev, &key);
        let natural = (is_conn_word(&key) || is_conn_pair(&key, &nxt)) && !is_conn_word(&prev);
        if natural && !inside_pair && left >= min_left && best_nat.is_none_or(|b| d < b.0) {
            best_nat = Some((d, j));
        }
        let plain_ok = !inside_pair && !(is_number_word(&words[j - 1]) && is_number_word(&words[j]));
        if plain_ok && best_plain.is_none_or(|b| d < b.0) {
            best_plain = Some((d, j));
        }
    }
    if let Some((_, j)) = best_nat {
        return j;
    }
    if let Some((_, j)) = best_plain {
        return j;
    }
    let mut end = end_cap;
    while end > start + 1 && end < words.len() && is_conn_pair(&conn_key(&words[end - 1]), &conn_key(&words[end])) {
        end -= 1;
    }
    end
}

/// `_split_long_part`: a part longer than `max_chars` with no punctuation left, cut by words
/// into pieces of about equal length; `<en>…</en>` stays whole.
fn split_long_part(part: &str, max_chars: usize) -> Vec<String> {
    let words: Vec<String> = TOKEN_KEEP_EN.find_iter(part).map(|m| m.as_str().to_string()).collect();
    let min_left = max_chars / 3;
    let mut pieces = Vec::new();
    let mut start = 0;
    while start < words.len() {
        let rest = span_len(&words, start, words.len());
        if rest <= max_chars {
            pieces.push(words[start..].join(" "));
            break;
        }
        let mut full = start + 1;
        while full < words.len() && span_len(&words, start, full + 1) <= max_chars {
            full += 1;
        }
        if fits(span_len(&words, start, full), span_len(&words, full, words.len()), max_chars) {
            pieces.push(words[start..].join(" "));
            break;
        }
        let n_pieces = rest.div_ceil(max_chars);
        let end = balanced_cut(&words, start, rest as f64 / n_pieces as f64, max_chars, min_left);
        pieces.push(words[start..end].join(" "));
        start = end;
    }
    pieces
}

/// RE_MINOR_PUNCT.split: cut at the whitespace run right after `, ; : - – —`.
fn split_minor_punct(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < chars.len() {
        if py_space(chars[i]) && i > 0 && ",;:-–—".contains(chars[i - 1]) {
            out.push(chars[start..i].iter().collect());
            while i < chars.len() && py_space(chars[i]) {
                i += 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }
    out.push(chars[start..].iter().collect());
    out
}

/// `pack_sentences_into_chunks`: greedy, in order; only a sentence longer than `max_chars` is cut,
/// first at `,;:`, then by words.
pub fn pack_sentences(sentences: &[String], max_chars: usize) -> Vec<String> {
    let mut chunks: Vec<String> = Vec::new();
    let mut buffer = String::new();
    let join = |b: &str, p: &str| if b.is_empty() { p.to_string() } else { format!("{b} {p}") };
    for sentence in sentences {
        let sentence = py_strip(sentence);
        if sentence.is_empty() {
            continue;
        }
        if clen(sentence) > max_chars {
            if !buffer.is_empty() {
                chunks.push(std::mem::take(&mut buffer));
            }
            for part in split_minor_punct(sentence) {
                let part = py_strip(&part);
                if part.is_empty() {
                    continue;
                }
                if fits(clen(&buffer), clen(part), max_chars) {
                    buffer = join(&buffer, part);
                } else {
                    if !buffer.is_empty() {
                        chunks.push(std::mem::take(&mut buffer));
                    }
                    buffer = part.to_string();
                    if clen(&buffer) > max_chars {
                        let mut pieces = split_long_part(&buffer, max_chars);
                        buffer = pieces.pop().unwrap_or_default();
                        chunks.extend(pieces);
                    }
                }
            }
        } else if !buffer.is_empty() && !fits(clen(&buffer), clen(sentence), max_chars) {
            chunks.push(std::mem::replace(&mut buffer, sentence.to_string()));
        } else {
            buffer = join(&buffer, sentence);
        }
    }
    if !buffer.is_empty() {
        chunks.push(buffer);
    }
    chunks.into_iter().map(|c| py_strip(&c).to_string()).filter(|c| !c.is_empty()).collect()
}

// ── chunks with gaps ─────────────────────────────────────────────────────────────────────

/// `_classify_gap`: after `.!?` a sentence gap, otherwise a minor one.
fn classify_gap(chunk: &str) -> Gap {
    match chunk.trim_end_matches(py_space).chars().last() {
        Some('.' | '!' | '?') => Gap::Sentence,
        _ => Gap::Minor,
    }
}

fn effective_len(chunk: &str) -> usize {
    clen(py_strip(&EMOTION_TOKEN.replace_all(chunk, "")))
}

/// `_merge_short_chunks`: the shortest chunk under `min_chars` joins a neighbour, preferring a
/// boundary that is not a paragraph break, then the shorter neighbour, then the right one.
fn merge_short_chunks(chunks: &mut Vec<String>, gaps: &mut Vec<Gap>, min_chars: usize) {
    while chunks.len() > 1 {
        let Some(i) = (0..chunks.len())
            .filter(|&k| effective_len(&chunks[k]) < min_chars)
            .min_by_key(|&k| effective_len(&chunks[k]))
        else {
            break;
        };
        // (not a para break, -neighbour length); max picks the first of equals, and R comes first.
        let mut best: Option<((bool, i64), bool)> = None; // (priority, is_right)
        if i < chunks.len() - 1 {
            best = Some(((gaps[i] != Gap::Para, -(clen(&chunks[i + 1]) as i64)), true));
        }
        if i > 0 {
            let p = (gaps[i - 1] != Gap::Para, -(clen(&chunks[i - 1]) as i64));
            if best.is_none_or(|b| p > b.0) {
                best = Some((p, false));
            }
        }
        if best.unwrap().1 {
            let next = chunks.remove(i + 1);
            chunks[i] = format!("{} {}", chunks[i], next);
            gaps.remove(i);
        } else {
            let cur = chunks.remove(i);
            chunks[i - 1] = format!("{} {}", chunks[i - 1], cur);
            gaps.remove(i - 1);
        }
    }
}

/// `normalize_to_chunks_v3_with_gaps(text, max_chars, min_chunk_chars)`: chunks of NORMALIZED
/// text (cues as `<|emotion_k|>`), and `gaps[i]` between chunk i and i + 1.
pub fn chunks_with_gaps(text: &str, ph: &Phonemizer, max_chars: usize, min_chunk_chars: usize) -> (Vec<String>, Vec<Gap>) {
    if text.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let keep_cues = text.contains('[') || text.contains("<|emotion_");
    let mut chunks: Vec<String> = Vec::new();
    let mut gaps: Vec<Gap> = Vec::new();
    for para in text.split(['\r', '\n']).filter(|p| !py_strip(p).is_empty()) {
        let sentences = split_into_sentences(para);
        if sentences.is_empty() {
            continue;
        }
        let normalized: Vec<String> = sentences.iter().map(|s| ph.normalize_sentence(s, keep_cues)).collect();
        let para_chunks = pack_sentences(&normalized, max_chars);
        if para_chunks.is_empty() {
            continue;
        }
        if !chunks.is_empty() {
            gaps.push(Gap::Para);
        }
        for (j, c) in para_chunks.into_iter().enumerate() {
            if j > 0 {
                gaps.push(Gap::Sentence); // classified again below
            }
            chunks.push(c);
        }
    }
    let mut chunks: Vec<String> = chunks.iter().map(|c| apply_punc_norm(c)).collect();
    for (i, g) in gaps.iter_mut().enumerate() {
        if *g != Gap::Para {
            *g = classify_gap(&chunks[i]);
        }
    }
    merge_short_chunks(&mut chunks, &mut gaps, min_chunk_chars);
    (chunks, gaps)
}
