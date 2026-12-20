//! Compare the Rust babble guard measurements and edge silence with Python's on the same audio.
//! Usage: audio-check <cases.jsonl from dump_audio.py>
#![allow(dead_code)]

#[path = "../audio.rs"]
mod audio;
#[path = "../frames.rs"]
mod frames;

fn main() {
    let path = std::env::args().nth(1).expect("cases.jsonl");
    let (mut n, mut ok) = (0, 0);
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let c: serde_json::Value = serde_json::from_str(line).unwrap();
        let wav: Vec<f32> = c["wav"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
        let ph = c["phonemes"].as_str().unwrap();
        let s = audio::babble_suspect(&wav, 48000, ph, c["cap"].as_u64().unwrap() as usize, c["n_frames"].as_u64().unwrap() as usize);
        let got = serde_json::json!([s.bad, s.syllables, s.bursts, s.frames]);
        let edge = audio::edge_silence(&wav, 48000);
        let got_edge = serde_json::json!([edge.0, edge.1]);
        n += 1;
        if got == c["suspect"] && got_edge == c["edge"] {
            ok += 1;
        } else {
            println!("DIFF {}: suspect {got} vs {}, edge {got_edge} vs {}", c["label"], c["suspect"], c["edge"]);
        }
    }
    println!("{ok} / {n} takes identical (babble verdict, syllables, bursts, frames, edge silence)");
}
