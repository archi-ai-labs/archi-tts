//! Compare the Rust chunker with Python's normalize_to_chunks_v3_with_gaps (and the phonemes of
//! each chunk) on JSON lines {text, chunks, gaps, phonemes}, without loading the model.
//! Usage: chunk-check <sea_g2p.bin> <cases.jsonl>
#![allow(dead_code)] // shares modules with the main binary

#[path = "../chunk.rs"]
mod chunk;
#[path = "../phonemize.rs"]
mod phonemize;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let ph = phonemize::Phonemizer::new(&args[1]).expect("load sea-g2p");
    let data = std::fs::read_to_string(&args[2]).expect("read cases");
    let (mut n, mut ok, mut n_chunks) = (0, 0, 0);
    let t = std::time::Instant::now();
    for line in data.lines() {
        let c: serde_json::Value = serde_json::from_str(line).unwrap();
        let strs = |k: &str| -> Vec<String> { c[k].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect() };
        let text = c["text"].as_str().unwrap();
        n += 1;
        let (chunks, gaps) = chunk::chunks_with_gaps(text, &ph, chunk::MAX_CHARS, chunk::MIN_CHUNK_CHARS);
        n_chunks += chunks.len();
        let gaps: Vec<String> = gaps.iter().map(|g| g.name().to_string()).collect();
        let phs: Vec<String> = chunks.iter().map(|c| ph.phonemize(c)).collect();
        if chunks == strs("chunks") && gaps == strs("gaps") && phs == strs("phonemes") {
            ok += 1;
        } else {
            println!("DIFF #{n}: {:?}", text.chars().take(80).collect::<String>());
            if chunks != strs("chunks") {
                println!("  rust chunks:   {chunks:?}\n  python chunks: {:?}", strs("chunks"));
            } else if gaps != strs("gaps") {
                println!("  rust gaps:   {gaps:?}\n  python gaps: {:?}", strs("gaps"));
            } else {
                for (a, b) in phs.iter().zip(strs("phonemes")) {
                    if *a != b {
                        println!("  rust:   {a}\n  python: {b}");
                    }
                }
            }
        }
    }
    println!("{ok} / {n} texts identical ({n_chunks} chunks), {:.1} ms per text", t.elapsed().as_secs_f64() * 1e3 / n.max(1) as f64);
}
