//! Frame cap per chunk: vieneu_utils.core_utils.max_expected_frames and syllable_count.

use regex::Regex;
use std::sync::LazyLock;

const MAX_FRAMES_PER_PHONE: f64 = 2.0;
const FRAME_CAP_SLACK: usize = 24;
const SINGLE_WORD_MAX_FRAMES: usize = 13;
const SYLLABLE_CAP_PER_EXTRA: usize = 5;
const SYLLABLE_CAP_MAX_SYL: usize = 4;
const SINGLE_WORD_MAX_PHONES: usize = 24;
const IPA_VOWELS: &str = "aeiouyæɐɑɒɔəɘɛɜɤɯɵøœʉʊʌɪɨɚɝᵻᵿ";

static MARKUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\|emotion_\d+\|>|</?en>").unwrap());

/// Python's str.isdigit for the characters phonemes can hold.
fn is_digit(c: char) -> bool {
    c.is_numeric()
}

pub fn syllable_count(phonemes: &str) -> usize {
    let stripped = MARKUP.replace_all(phonemes, "");
    let mut total = 0;
    for tok in stripped.split_whitespace() {
        let (mut groups, mut in_v, mut consonant_seen) = (0, false, true);
        for ch in tok.chars() {
            if IPA_VOWELS.contains(ch) {
                if !in_v && consonant_seen {
                    groups += 1;
                }
                in_v = true;
                consonant_seen = false;
            } else if "ːˈˌ".contains(ch) || is_digit(ch) {
                if "ˈˌ".contains(ch) && groups > 0 {
                    in_v = false;
                    consonant_seen = true;
                } else {
                    in_v = false;
                }
            } else {
                in_v = false;
                consonant_seen = true;
            }
        }
        if tok.chars().any(|c| c.is_alphabetic()) {
            total += groups.max(1);
        }
    }
    total
}

pub fn is_cue_only(phonemes: &str) -> bool {
    phonemes.contains("<|emotion_") && !MARKUP.replace_all(phonemes, "").chars().any(|c| c.is_alphabetic())
}

pub fn max_expected_frames(phonemes: &str) -> usize {
    let eff_len = MARKUP.replace_all(phonemes, "").chars().count();
    let mut cap = FRAME_CAP_SLACK + (MAX_FRAMES_PER_PHONE * eff_len as f64).ceil() as usize;
    if is_cue_only(phonemes) {
        return cap.min(SINGLE_WORD_MAX_FRAMES);
    }
    if !phonemes.contains("<|emotion_") {
        let syl = syllable_count(phonemes).max(1);
        if syl <= SYLLABLE_CAP_MAX_SYL && eff_len <= SINGLE_WORD_MAX_PHONES * syl {
            cap = cap.min(SINGLE_WORD_MAX_FRAMES + SYLLABLE_CAP_PER_EXTRA * (syl - 1));
        }
    }
    cap
}
