//! After the model: the babble guard (vieneu_utils.core_utils babble_suspect, babble_prefer,
//! count_speech_bursts) and joining chunks with pauses (join_audio_chunks with silence_ps,
//! pause_pad_samples, edge_silence).
//!
//! numpy compares a float32 array with a Python float in float32 (NEP 50), so the thresholds are
//! rounded to f32 before comparing, as there.

use crate::frames::{is_cue_only, syllable_count};

pub const BABBLE_MAX_RETRIES: usize = 2;
const BABBLE_MAX_SYLLABLES: usize = 3;
const BURST_THRESH_DB: f64 = -18.0;
const BURST_MIN_GAP_MS: usize = 60;
const BURST_MIN_MS: usize = 30;
const EDGE_THRESH_DB: f64 = -45.0;

/// `count_speech_bursts`: energy bursts (about one per syllable) in 10 ms windows.
fn count_speech_bursts(wav: &[f32], sr: usize) -> usize {
    let hop = (sr / 100).max(1);
    let n = wav.len() / hop;
    if n == 0 {
        return 0;
    }
    let env: Vec<f32> = wav[..n * hop]
        .chunks_exact(hop)
        .map(|w| ((w.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / hop as f64) as f32).sqrt())
        .collect();
    let peak = env.iter().cloned().fold(f32::MIN, f32::max) as f64;
    if peak <= 1e-6 {
        return 0;
    }
    let thresh = (peak * 10f64.powf(BURST_THRESH_DB / 20.0)) as f32;
    let (min_gap, min_len) = ((BURST_MIN_GAP_MS / 10).max(1), (BURST_MIN_MS / 10).max(1));
    let mut bursts: Vec<(usize, usize)> = Vec::new();
    let (mut start, mut last_on): (Option<usize>, usize) = (None, 0);
    for (i, &e) in env.iter().enumerate() {
        if e > thresh {
            match start {
                None => start = Some(i),
                Some(s) if i - last_on > min_gap => {
                    bursts.push((s, last_on));
                    start = Some(i);
                }
                _ => {}
            }
            last_on = i;
        }
    }
    if let Some(s) = start {
        bursts.push((s, last_on));
    }
    bursts.iter().filter(|(a, b)| b - a + 1 >= min_len).count()
}

/// `babble_suspect` → (suspect, syllables, bursts, frames).
#[derive(Clone, Copy, Debug)]
pub struct Suspect {
    pub bad: bool,
    #[allow(dead_code)] // compared by audio-check
    pub syllables: usize,
    pub bursts: usize,
    pub frames: usize,
}

pub fn babble_suspect(wav: &[f32], sr: usize, phonemes: &str, cap_frames: usize, n_frames: usize) -> Suspect {
    if is_cue_only(phonemes) {
        // A laugh is many bursts: only the frame cap tells.
        return Suspect { bad: n_frames + 1 >= cap_frames, syllables: 0, bursts: 0, frames: n_frames };
    }
    let syl = syllable_count(phonemes);
    if syl == 0 || syl > BABBLE_MAX_SYLLABLES || phonemes.contains("<|emotion_") {
        return Suspect { bad: false, syllables: syl, bursts: 0, frames: 0 };
    }
    let bursts = count_speech_bursts(wav, sr);
    let hit_cap = syl <= 2 && n_frames + 1 >= cap_frames;
    Suspect { bad: bursts > syl || hit_cap, syllables: syl, bursts, frames: n_frames }
}

/// `babble_prefer`: is the new take better than the old one.
pub fn babble_prefer(new: Suspect, old: Suspect) -> bool {
    if new.bad != old.bad {
        return !new.bad;
    }
    new.bursts < old.bursts || (new.bursts == old.bursts && new.frames < old.frames)
}

/// `edge_silence` → (lead, tail) silent samples, by mean |x| over 10 ms windows under -45 dB.
pub fn edge_silence(wav: &[f32], sr: usize) -> (usize, usize) {
    let n_samp = wav.len();
    let win = (sr / 100).max(1);
    let n_win = n_samp / win;
    if n_win == 0 {
        return (n_samp, 0);
    }
    let thresh = 10f64.powf(EDGE_THRESH_DB / 20.0) as f32;
    let above: Vec<usize> = wav[..n_win * win]
        .chunks_exact(win)
        .enumerate()
        .filter(|(_, w)| ((w.iter().map(|&x| x.abs() as f64).sum::<f64>() / win as f64) as f32) > thresh)
        .map(|(i, _)| i)
        .collect();
    match (above.first(), above.last()) {
        (Some(&a), Some(&b)) => (a * win, n_samp - (b + 1) * win),
        _ => (n_samp, 0),
    }
}

/// `pause_pad_samples`: zeros to add so that the silence heard between two chunks (the tail of
/// the first, the zeros, the lead of the second) reaches `pause_s`.
fn pause_pad_samples(prev: &[f32], next: &[f32], sr: usize, pause_s: f64) -> usize {
    let (lead_prev, mut tail) = edge_silence(prev, sr);
    if lead_prev == prev.len() {
        tail = prev.len();
    }
    let (lead, _) = edge_silence(next, sr);
    ((pause_s * sr as f64) as i64 - tail as i64 - lead as i64).max(0) as usize
}

/// `join_audio_chunks(chunks, sr, silence_ps=...)`: the audio of each chunk is kept whole.
pub fn join(chunks: &[Vec<f32>], sr: usize, pauses: &[f64]) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        if i > 0 {
            let pad = pause_pad_samples(&chunks[i - 1], c, sr, pauses.get(i - 1).copied().unwrap_or(0.0));
            out.extend(std::iter::repeat_n(0.0, pad));
        }
        out.extend_from_slice(c);
    }
    out
}
