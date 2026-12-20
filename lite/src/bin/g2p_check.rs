//! Compare the Rust phonemizer with Python's on a TSV of `text<TAB>phonemes` lines.
//! Usage: g2p-check <sea_g2p.bin> <expected.tsv>
#![allow(dead_code)] // shares modules with the main binary

#[path = "../phonemize.rs"]
mod phonemize;

use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let t0 = Instant::now();
    let p = phonemize::Phonemizer::new(&args[1]).expect("load sea_g2p.bin");
    println!("load {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
    let data = std::fs::read_to_string(&args[2]).expect("read tsv");
    let (mut ok, mut n) = (0, 0);
    let t = Instant::now();
    for line in data.lines() {
        let Some((text, want)) = line.split_once('\t') else { continue };
        n += 1;
        let got = p.phonemize(text);
        if got == want {
            ok += 1;
        } else {
            println!("DIFF: {text}\n  python: {want}\n  rust:   {got}");
        }
    }
    println!("{ok} / {n} identical, {:.2} ms per sentence", t.elapsed().as_secs_f64() * 1000.0 / n.max(1) as f64);
}
