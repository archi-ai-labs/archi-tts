# Spike: VieNeu Turbo (lite) in Rust

Date: 2026-12-20. Question: can the lite edition of archi-tts run without Python, so Dev Buddy can
offer Vietnamese voices as a small optional download?

**Answer: yes.** One Rust binary takes Vietnamese text of any length and a preset voice name and
writes the same speech as vieneu's `Vieneu.infer`, sample for sample: the same chunks, the same
pauses between them, the same babble guard. It reads the model files as they are downloaded today.
No Python, no numpy, no conversion step.

## What the spike covers

| File | Ports | Python original |
|---|---|---|
| `src/phonemize.rs` | text → phonemes: sea-g2p normalizer and G2P (as a Rust library) plus the emotion-tag handling | `vieneu_utils.phonemize_text.phonemize_text_with_emotions` |
| `src/tokenizer.rs` | phonemes → token ids: NFC, added tokens, the regex pre-tokenizer, byte-level BPE, read from `tokenizer.json` | Hugging Face `tokenizers`, `encode(..., add_special_tokens=False)` |
| `src/assets.rs` | `config.json`, `vieneu_v3_heads.npz` (zip of .npy, read directly), preset voices (`voices_v3_turbo.json`: speaker embedding, reference codes with the encoder pad frame dropped, aliases, default voice) | `OnnxV3LiteEngine.__init__`, `_load_v3_voices`, `strip_encoder_pad_frame` |
| `src/frames.rs` | the frame cap per chunk and the syllable counter behind it | `max_expected_frames`, `syllable_count` |
| `src/chunk.rs` | long text → chunks and the kind of pause after each: paragraphs, quote-aware sentence split on the raw text, normalize per sentence, packing by normalized length with relative slack, cutting long runs at connectives without splitting numbers, `<en>` kept whole, punc_norm per chunk, short chunks merged | `normalize_to_chunks_v3_with_gaps` and the core_utils helpers it calls |
| `src/audio.rs` | babble guard (energy bursts against syllables, the frame-cap rule, which take to keep), joining chunks with pauses measured against the silence already there | `babble_suspect`, `babble_prefer`, `count_speech_bursts`, `join_audio_chunks`, `pause_pad_samples`, `edge_silence` |
| `src/main.rs` | prompt rows, embeddings, speaker anchor, backbone + KV cache, acoustic decoder, repetition window, sampling, end-of-speech, MOSS codec; one chunk with retries, a whole text | `OnnxV3LiteEngine.infer`, `Vieneu.infer` |

The ONNX graphs run in ONNX Runtime, loaded at run time from a dylib (`ort` with `load-dynamic`),
here the `libonnxruntime.1.32.0.dylib` from the Python `onnxruntime` wheel, so both sides run the
same runtime. Matrix-vector products go through Accelerate's `cblas_sgemv`, as numpy's do (see
"Bit for bit" below). Crates: `ort`, `sea-g2p-rs`, `regex`, `fancy-regex`, `serde_json`,
`unicode-normalization`.

Not in the spike: archi-tts's own layer (lexicon, scripts, loudness, the HTTP API), streaming, the
watermark (vieneu only adds it when `resemble-perth` is installed, which archi-tts does not do).

## Whole texts

`dump_long.py` runs 7 texts through `Vieneu.infer` (greedy, no watermark): one and two paragraphs,
a one-word answer, a quote with questions inside, a cue, a 400-character run-on sentence that has to
be cut, a heading line. `archi-tts-lite check-long` compares chunks, gaps, phonemes per chunk and
the joined audio: **7 / 7 identical**, 58.9 s of audio in 14.1 s (RTF 0.24), peak RSS 2.2 GB.

The chunker on its own (`chunk-check`, no model loaded) against Python on 557 texts, 2,036 chunks:
**557 / 557 identical** chunks, gaps and phonemes, 4 ms per text. The texts: 24 hand cases (quotes
and brackets with `?` inside, unbalanced quotes, `3.5` and `8.30` that must not end a sentence,
ellipses, run-on sentences, numbers spelled out, dashes, cues, headings, empty lines, `\r\n`, tabs,
`«»`, `「」`), archi-tts's README and CHANGELOG cut into documents, the private prose corpus grouped
into documents, and 400 random texts mixing words, punctuation, unbalanced brackets, numbers,
newlines and cues (`dump_chunks.py`, fixed seed).

The babble guard on its own (`audio-check`) against Python on 102 takes (each take as is, twice
over, quieter, padded with silence, cut short, silence alone): **102 / 102** identical verdicts,
syllable and burst counts, and edge silence. Greedy runs never retry (the retake would be the
same), so the guard was also run sampled: "Được." retried in 4 of 12 Rust runs and in 8 of 24
Python runs, the same rate.

## End to end: text in, audio out

`dump_e2e.py` runs 14 cases through vieneu's own Python engine, one chunk each, greedy (temperature
0, so both sides are deterministic), 13 different preset voices. `archi-tts-lite check` runs the
same text and voice and compares every stage:

| Stage | Identical |
|---|---|
| Phonemes | 14 / 14 |
| Token ids | 14 / 14 |
| Frame cap | 14 / 14 |
| Codes (every codebook of every frame) | 14 / 14 |
| Audio (max sample difference 0) | 14 / 14 |

The cases cover plain sentences, a date and a percentage, a time and a room number, English words
in a Vietnamese sentence, `[cười]` and `[thở dài]` cues, a cue alone, one-word and two-word chunks,
a URL, money with thousands separators, a Roman numeral, a question.

Speed (M-series Mac, 5 intra-op threads, CPU provider): 58.7 s of audio in 14.8 s, real-time factor
0.24; Python on the same cases: 16.8 s for the whole run including its own start. A 3.3 s sentence
takes 0.76 s. Load: 0.75 s for the four sessions, tokenizer, voices and heads (Python: 1.4–1.6 s
for `Vieneu()`).

Memory (peak RSS of the whole process):

| Run | Rust | Python |
|---|---|---|
| One 3.3 s sentence | 1.1 GB | about 2 GB |
| 13 cases, up to 5.3 s each | 1.3 GB | |
| 7 whole texts, chunks up to 10.4 s | 2.2 GB | 2.6 GB |
| All 14, including the URL case | 5.5 GB | 6.1 GB |

The URL case is a babble: both engines read the URL letter by letter, never stop and run into the
300-frame limit, then the codec decodes 24 s at once. archi-tts's babble guard and chunking keep
real requests far from that. Peak memory follows the longest chunk the codec decodes in one go
(a 256-character chunk is about 10 s); decoding in windows, as the streaming path does, would cap it.
Turning ONNX Runtime's arena off (`--no-arena`) did not lower the
peak (6.0 GB), so it stays on.

### Tokenizer on its own

`tok-check` compares `tokenizer.rs` with Hugging Face `tokenizers` on 669 phoneme strings
(`g2p/ids.tsv`, regenerated, not committed): the 51 hand cases, the 600 prose lines, and edge cases
(emotion tokens back to back and glued to words, other added tokens, a partial `<|emo`, emoji, runs
of spaces, newlines, tabs, English contractions, digits, a decomposed accent that NFC composes).
**669 / 669 identical**, 66 µs per line.

## G2P

`src/phonemize.rs` calls sea-g2p's Vietnamese normalizer (with punctuation normalization) and G2P
engine as a Rust library (`sea-g2p-rs`, tag `v0.10.0`, `default-features = false`, so no PyO3),
plus the ~40 lines of emotion-tag handling that live in Python. sea-g2p is already Rust inside its
Python wheel, so this is the same code, not a rewrite. The tag matches what archi-tts pins in
`uv.lock`, and the `sea_g2p.bin` in the tag has the same SHA-256 as the installed wheel's.

`g2p-check` compares it with Python on `text<TAB>phonemes` files:

| Set | Lines | Identical | Rust time |
|---|---|---|---|
| `g2p/expected.tsv`: hand-written cases (numbers, dates, times, money, units, phone numbers, emails, URLs, Roman numerals, English words, abbreviations, emotion tags, an unknown tag, short sentences) | 51 | 51 | 1.6 ms per line |
| Real Vietnamese prose from local docs (`g2p/corpus.tsv`, not committed: private text) | 600 | 600 | 0.5 ms per line |

## Bit for bit

The first long-text run matched 5 of 7. The two misses were chunks of 120+ frames where the
codes parted at one frame (frame 21 of 119, frame 111 of 125) with a clear margin (0.036), so not a
rounding tie at that step. Python itself does the same: add relative noise of 1e-7 to its own prompt
embeddings and it parts at exactly frame 21, codebook 12, ending at the 117 frames Rust gave. The
model sits on a knife edge there, and any difference in the last bit of the input tips it.

The last bit came from the speaker anchor: numpy computes `v @ W.T` with Apple's Accelerate
(`cblas_sgemv`, not correctly rounded: only 147 of 768 values equal the exactly rounded product) and
sums float32 pairwise for `mean()` and `var()`. The spike now calls the same `cblas_sgemv` (row
major, no transpose: identical to numpy on every value tried) for the anchor and for the acoustic
and text logits, and sums with numpy's pairwise scheme. After that every check is exact, and
speed did not change. Elsewhere (another BLAS, Linux) parity would hold to rounding only, and long
chunks could part the same way; the speech is equally valid either way.

## Gotchas

- On macOS `ort` registers the CoreML provider by default. CoreML rejects the acoustic decoder's
  empty KV cache (`past_k_0` with 0 rows). `with_auto_device(AutoDevicePolicy::PreferCPU)` keeps
  it on the CPU, as the Python engine does.
- In a zip central directory entry the local header offset sits at byte 42 (the spike read byte
  46 at first and crashed). numpy may also write zip64 extra fields; the reader handles both.
- The pre-tokenizer regex has a lookahead (`\s+(?!\S)`), which the `regex` crate does not support:
  `fancy-regex`, already a dependency of sea-g2p.

## Size of a Python-free lite install

| Part | Size |
|---|---|
| VieNeu backbone, heads, graphs, tokenizer, config (`onnx_update/`) | 453 MB |
| MOSS codec, decoder only | 43 MB |
| ONNX Runtime dylib | 34 MB |
| sea-g2p data (`sea_g2p.bin`) | 60 MB |
| Preset voices (`voices_v3_turbo.json`) | 0.2 MB |
| Binary (this spike: 5.6 MB, sea-g2p included; Accelerate ships with macOS) | ~6 MB |
| **Total** | **~0.6 GB**, against ~1.3 GB for the Python lite edition |

## What a full port still needs

1. ~~G2P~~, ~~tokenizer~~, ~~weights and voices~~, ~~frame cap~~, ~~chunking and pauses~~,
   ~~babble guard~~: done, see above. Keep sea-g2p pinned to the version archi-tts uses (0.10.0
   today; upstream is at 0.13): another version changes the phonemes, and so the speech.
2. **Memory:** decode long chunks in windows (the codec has a step graph for streaming) so peak
   memory stays near 1.1 GB whatever the chunk length.
3. **archi-tts's own layer:** number and date normalization, the lexicon, script parsing, loudness
   (the numpy BS.1770 meter added for the no-ffmpeg path ports as is), the HTTP API that Dev Buddy
   will call.
4. **Sampled mode parity:** the spike's RNG is not numpy's. Speech sounds the same, but codes cannot
   be compared; either port numpy's PCG64 or accept that only greedy runs are compared in CI.
5. **Parity tests in CI:** the dump scripts' output as golden files, the four checks as the test.

The full edition (OmniVoice, PyTorch on the GPU) stays in Python as the optional upgrade.

## Reproduce

```bash
cd lite
cargo build --release
PY=../.venv/lib/python3.11/site-packages
ARGS=(--model "$(ls -d ~/.cache/huggingface/hub/models--pnnbao-ump--VieNeu-TTS-v3-Turbo/snapshots/*/onnx_update)"
      --codec "$(ls -d ~/.cache/huggingface/hub/models--OpenMOSS-Team--MOSS-Audio-Tokenizer-Nano-ONNX/snapshots/*)"
      --ort $PY/onnxruntime/capi/libonnxruntime.1.32.0.dylib
      --g2p $PY/sea_g2p/sea_g2p.bin --voices $PY/vieneu/assets/voices_v3_turbo.json)
target/release/archi-tts-lite "${ARGS[@]}" say "Xin chào, đây là Dev Buddy." --voice "Ngọc Huyền" --out hello.wav
target/release/archi-tts-lite "${ARGS[@]}" say "Xin chào." --sample 7 --out sampled.wav
target/release/archi-tts-lite "${ARGS[@]}" say --file long.txt --voice "Thái Sơn" --sample 3 --out long.wav
target/release/archi-tts-lite "${ARGS[@]}" voices

# Parity with Python
../.venv/bin/python dump_e2e.py e2e
target/release/archi-tts-lite "${ARGS[@]}" check e2e/cases.tsv e2e
../.venv/bin/python dump_long.py e2e
target/release/archi-tts-lite "${ARGS[@]}" check-long e2e/long.jsonl e2e
../.venv/bin/python dump_chunks.py e2e/chunks.jsonl ../README.md ../CHANGELOG.md
target/release/chunk-check $PY/sea_g2p/sea_g2p.bin e2e/chunks.jsonl
../.venv/bin/python dump_audio.py e2e/audio.jsonl e2e
target/release/audio-check e2e/audio.jsonl
target/release/g2p-check $PY/sea_g2p/sea_g2p.bin g2p/expected.tsv
```

`tok-check <tokenizer.json> <ids.tsv>` takes `phonemes<TAB>ids` lines from Hugging Face
`tokenizers` (`encode(p, add_special_tokens=False).ids`).
