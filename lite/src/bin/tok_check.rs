//! Compare the Rust tokenizer with Hugging Face's on `phonemes<TAB>ids` lines.
//! Usage: tok-check <tokenizer.json> <ids.tsv>
#![allow(dead_code)] // shares modules with the main binary

#[path = "../tokenizer.rs"]
mod tokenizer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tok = tokenizer::Tokenizer::from_file(std::path::Path::new(&args[1])).expect("load tokenizer");
    let data = std::fs::read_to_string(&args[2]).expect("read tsv");
    let (mut ok, mut n) = (0, 0);
    let t = std::time::Instant::now();
    for line in data.lines() {
        let Some((text, want)) = line.rsplit_once('\t') else { continue };
        let text = text.replace("\\n", "\n");
        n += 1;
        let got: Vec<String> = tok.encode(&text).iter().map(|i| i.to_string()).collect();
        if got.join(" ") == want {
            ok += 1;
        } else {
            println!("DIFF: {text:?}\n  hf:   {want}\n  rust: {}", got.join(" "));
        }
    }
    println!("{ok} / {n} identical, {:.1} µs per line", t.elapsed().as_secs_f64() * 1e6 / n.max(1) as f64);
}
