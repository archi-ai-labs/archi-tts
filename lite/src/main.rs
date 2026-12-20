//! archi-tts-lite: Vietnamese speech with VieNeu-TTS v3 Turbo (ONNX) and no Python.
//!
//! text → chunks and pauses (`chunk.rs`) → phonemes (sea-g2p, `phonemize.rs`) → token ids
//! (`tokenizer.rs`) → prompt rows with the preset voice's reference codes (`assets.rs`) → embeddings
//! and speaker anchor (here) → backbone (prefill + decode step), acoustic decoder and MOSS codec in
//! ONNX Runtime, loaded at run time from a dylib → babble guard and joining (`audio.rs`).
//! Mirrors vieneu's `OnnxV3LiteEngine.infer` per chunk and `Vieneu.infer` per text, bit for bit on
//! greedy runs (FINDINGS.md). `serve` (`server.rs`) offers the same HTTP API as archi-tts's Python
//! server; `fetch` (`fetch.rs`) downloads the model files.

mod assets;
mod audio;
mod chunk;
mod fetch;
mod frames;
mod phonemize;
mod server;
mod tokenizer;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Instant;

use ort::session::{Session, SessionInputValue, builder::{AutoDevicePolicy, GraphOptimizationLevel}};
use ort::value::{DynValue, Tensor};

use assets::{Config, Voice, Voices};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

const REP_WINDOW: usize = 64; // rep_history.DEFAULT_REP_WINDOW
const MAX_NEW_FRAMES: usize = 300;

/// Sliding-window repetition history of one codebook (rep_history._ChannelWindow).
#[derive(Default)]
struct Window {
    seen: HashMap<i64, usize>,
    order: VecDeque<i64>,
}
impl Window {
    fn add(&mut self, code: i64) {
        *self.seen.entry(code).or_default() += 1;
        self.order.push_back(code);
        if self.order.len() > REP_WINDOW {
            let old = self.order.pop_front().unwrap();
            let n = self.seen.get_mut(&old).unwrap();
            if *n <= 1 {
                self.seen.remove(&old);
            } else {
                *n -= 1;
            }
        }
    }
}

/// xorshift64*: the spike's RNG for sampled mode (no rand crate).
pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub(crate) struct Sampling {
    temperature: f32,
    top_k: usize,
    top_p: f32,
    rep_pen: f32,
}

fn argmax(v: &[f32]) -> usize {
    let mut best = 0;
    for i in 1..v.len() {
        if v[i] > v[best] {
            best = i;
        }
    }
    best
}

/// Greedy margins (best minus second best logit, after the penalty), one per code, for `check`
/// to tell a near tie from a real difference.
static MARGINS: std::sync::Mutex<Vec<f32>> = std::sync::Mutex::new(Vec::new());

fn margin(logits: &[f32]) -> f32 {
    let (mut a, mut b) = (f32::MIN, f32::MIN);
    for &x in logits {
        if x > a {
            b = a;
            a = x;
        } else if x > b {
            b = x;
        }
    }
    a - b
}

/// onnx_runtime_lite._sample
fn sample(mut logits: Vec<f32>, s: &Sampling, prev: &Window, rng: &mut Rng) -> usize {
    if (s.rep_pen - 1.0).abs() > 1e-9 {
        for &i in prev.seen.keys() {
            let x = logits[i as usize];
            logits[i as usize] = if x < 0.0 { x * s.rep_pen } else { x / s.rep_pen };
        }
    }
    if s.temperature <= 0.0 {
        MARGINS.lock().unwrap().push(margin(&logits));
        return argmax(&logits);
    }
    for x in logits.iter_mut() {
        *x /= s.temperature;
    }
    let mut cand: Vec<usize> = (0..logits.len()).collect();
    cand.sort_by(|&a, &b| logits[b].partial_cmp(&logits[a]).unwrap());
    if s.top_k > 0 && s.top_k < cand.len() {
        cand.truncate(s.top_k);
    }
    let m = logits[cand[0]];
    let mut p: Vec<f64> = cand.iter().map(|&i| ((logits[i] - m) as f64).exp()).collect();
    let sum: f64 = p.iter().sum();
    p.iter_mut().for_each(|x| *x /= sum);
    if s.top_p < 1.0 {
        let mut cum = 0.0;
        for x in p.iter_mut() {
            let keep = cum < s.top_p as f64;
            cum += *x;
            if !keep {
                *x = 0.0;
            }
        }
        let sum: f64 = p.iter().sum();
        p.iter_mut().for_each(|x| *x /= sum);
    }
    let r = rng.next_f64();
    let mut acc = 0.0;
    for (j, &x) in p.iter().enumerate() {
        acc += x;
        if r < acc {
            return cand[j];
        }
    }
    cand[p.len() - 1]
}

// numpy on macOS does `vector @ matrix.T` with Accelerate's cblas_sgemv, and sums float32 arrays
// pairwise. Doing the same here gives the same bits, so greedy runs match Python exactly even
// where the model sits on a knife edge (a 1e-7 nudge to the prompt flips a code there).
#[link(name = "Accelerate", kind = "framework")]
unsafe extern "C" {
    fn cblas_sgemv(
        order: i32,
        trans: i32,
        m: i32,
        n: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        x: *const f32,
        incx: i32,
        beta: f32,
        y: *mut f32,
        incy: i32,
    );
}

/// `x @ m.T` for a row-major (rows × x.len()) matrix: numpy's call, bit for bit.
fn matvec(m: &[f32], x: &[f32]) -> Vec<f32> {
    let cols = x.len();
    let rows = m.len() / cols;
    let mut y = vec![0f32; rows];
    const ROW_MAJOR: i32 = 101;
    const NO_TRANS: i32 = 111;
    unsafe {
        cblas_sgemv(ROW_MAJOR, NO_TRANS, rows as i32, cols as i32, 1.0, m.as_ptr(), cols as i32, x.as_ptr(), 1, 0.0, y.as_mut_ptr(), 1)
    };
    y
}

/// numpy's pairwise float32 sum (`np.add.reduce` on a contiguous array).
fn np_sum(a: &[f32]) -> f32 {
    let n = a.len();
    if n < 8 {
        return a.iter().fold(-0.0f32, |r, &x| r + x);
    }
    if n <= 128 {
        let mut r: [f32; 8] = a[..8].try_into().unwrap();
        let mut i = 8;
        while i < n - n % 8 {
            for j in 0..8 {
                r[j] += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for &x in &a[i..] {
            res += x;
        }
        return res;
    }
    let mut n2 = n / 2;
    n2 -= n2 % 8;
    np_sum(&a[..n2]) + np_sum(&a[n2..])
}

type Past = Vec<(DynValue, DynValue)>;

/// Run a graph whose outputs are [hidden, present_k_*, present_v_*]: the hidden state and the
/// KV cache, kept as ORT values (no copy).
fn run_split(sess: &mut Session, inputs: Vec<(String, SessionInputValue)>, n: usize) -> Res<(Vec<f32>, Past)> {
    let mut out = sess.run(inputs)?;
    let (_, hid) = out[0].try_extract_tensor::<f32>()?;
    let hidden = hid.to_vec();
    let past = (0..n)
        .map(|i| (out.remove(format!("present_k_{i}")).unwrap(), out.remove(format!("present_v_{i}")).unwrap()))
        .collect();
    Ok((hidden, past))
}

pub(crate) struct Tts {
    cfg: Config,
    tok: tokenizer::Tokenizer,
    g2p: phonemize::Phonemizer,
    voices: Voices,
    text_emb: Vec<f32>,  // (text_vocab, H)
    audio_emb: Vec<f32>, // (n_vq, audio_vocab, H)
    xvec_w: Vec<f32>,    // (H, spk_dim)
    xvec_b: Vec<f32>,
    xvec_ln_w: Vec<f32>,
    xvec_ln_b: Vec<f32>,
    xvec_ln_eps: f32,
    pre: Session,
    dec: Session,
    ac: Session,
    codec: Session,
}

struct Paths {
    model: PathBuf,
    codec: PathBuf,
    ort: PathBuf,
    g2p: PathBuf,
    voices: PathBuf,
    threads: usize,
    arena: bool,
}

fn session(env: &ort::environment::Environment, path: &Path, threads: usize, arena: bool) -> Res<Session> {
    // CPU only, like the Python engine: on macOS ort registers CoreML by default, which rejects
    // the acoustic decoder's empty KV cache. Without the arena, memory goes back to the system
    // after each run instead of staying reserved at the size of the longest chunk so far.
    Ok(Session::builder(env)?
        .with_auto_device(AutoDevicePolicy::PreferCPU)
        .map_err(|e| e.to_string())?
        .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(arena).build()])
        .map_err(|e| e.to_string())?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(|e| e.to_string())?
        .with_inter_threads(1)
        .map_err(|e| e.to_string())?
        .with_intra_threads(threads)
        .map_err(|e| e.to_string())?
        .with_intra_op_spinning(false)
        .map_err(|e| e.to_string())?
        .commit_from_file(path)?)
}

impl Tts {
    fn load(p: &Paths) -> Res<Self> {
        let cfg = Config::from_file(&p.model.join("config.json"))?;
        let mut heads = assets::read_npz(&p.model.join("vieneu_v3_heads.npz"))?;
        let mut take = |k: &str| heads.remove(k).map(|a| a.data).ok_or_else(|| format!("heads.npz: no {k}"));
        let (text_emb, audio_emb) = (take("text_emb")?, take("audio_emb")?);
        let (xvec_w, xvec_b, xvec_ln_w, xvec_ln_b) = (take("xvec_w")?, take("xvec_b")?, take("xvec_ln_w")?, take("xvec_ln_b")?);
        let xvec_ln_eps = take("xvec_ln_eps")?[0];
        let env = ort::init_from(&p.ort)?.build()?;
        Ok(Tts {
            tok: tokenizer::Tokenizer::from_file(&p.model.join("tokenizer.json"))?,
            g2p: phonemize::Phonemizer::new(p.g2p.to_str().unwrap())?,
            voices: Voices::from_file(&p.voices, cfg.n_vq)?,
            text_emb,
            audio_emb,
            xvec_w,
            xvec_b,
            xvec_ln_w,
            xvec_ln_b,
            xvec_ln_eps,
            pre: session(&env, &p.model.join("vieneu_prefill.onnx"), p.threads, p.arena)?,
            dec: session(&env, &p.model.join("vieneu_decode_step.onnx"), p.threads, p.arena)?,
            ac: session(&env, &p.model.join("vieneu_acoustic_cached.onnx"), p.threads, p.arena)?,
            codec: session(&env, &p.codec.join("moss_audio_tokenizer_decode_full.onnx"), p.threads, p.arena)?,
            cfg,
        })
    }

    fn h(&self) -> usize {
        self.cfg.hidden
    }
    fn text_row(&self, id: usize) -> &[f32] {
        &self.text_emb[id * self.h()..(id + 1) * self.h()]
    }
    fn audio_row(&self, ch: usize, id: usize) -> &[f32] {
        let o = (ch * self.cfg.audio_vocab + id) * self.h();
        &self.audio_emb[o..o + self.h()]
    }

    /// _speaker_anchor: Linear(spk_dim → H) + LayerNorm.
    fn speaker_anchor(&self, spk: &[f32]) -> Vec<f32> {
        let h = self.h();
        let v: Vec<f32> = matvec(&self.xvec_w, spk).iter().zip(&self.xvec_b).map(|(x, b)| x + b).collect();
        // v.mean(), v.var() in float32, as numpy computes them.
        let mean = np_sum(&v) / h as f32;
        let sq: Vec<f32> = v.iter().map(|x| (x - mean) * (x - mean)).collect();
        let var = np_sum(&sq) / h as f32;
        let sd = (var + self.xvec_ln_eps).sqrt();
        v.iter().enumerate().map(|(i, x)| (x - mean) / sd * self.xvec_ln_w[i] + self.xvec_ln_b[i]).collect()
    }

    /// _build_rows: [style, text_prompt_start, phone ids…, text_prompt_end] then one row per
    /// reference frame, (T, n_vq + 1), audio columns padded.
    fn build_rows(&self, ids: &[u32], voice: &Voice) -> Vec<i64> {
        let w = self.cfg.n_vq + 1;
        let mut text = vec![self.cfg.default_style, self.cfg.text_prompt_start];
        text.extend_from_slice(ids);
        text.push(self.cfg.text_prompt_end);
        let mut rows = Vec::with_capacity((text.len() + voice.codes.len() / self.cfg.n_vq) * w);
        for t in text {
            rows.push(t as i64);
            rows.extend(std::iter::repeat_n(self.cfg.audio_pad, self.cfg.n_vq));
        }
        for frame in voice.codes.chunks(self.cfg.n_vq) {
            rows.push(self.cfg.ref_slot);
            rows.extend_from_slice(frame);
        }
        rows
    }

    /// _embed_rows: same summation order as numpy (text row, then each audio column, then anchor).
    fn embed_rows(&self, rows: &[i64], anchor: &[f32]) -> Vec<f32> {
        let (h, w) = (self.h(), self.cfg.n_vq + 1);
        let t = rows.len() / w;
        let mut out = vec![0f32; t * h];
        for r in 0..t {
            let row = &rows[r * w..(r + 1) * w];
            let e = &mut out[r * h..(r + 1) * h];
            e.copy_from_slice(self.text_row(row[0] as usize));
            for ch in 0..self.cfg.n_vq {
                if row[ch + 1] != self.cfg.audio_pad {
                    for (x, y) in e.iter_mut().zip(self.audio_row(ch, row[ch + 1] as usize)) {
                        *x += *y;
                    }
                }
            }
            for (x, y) in e.iter_mut().zip(anchor) {
                *x += *y;
            }
        }
        out
    }

    fn audio_logits(&self, ch: usize, v: &[f32]) -> Vec<f32> {
        let n = self.cfg.audio_vocab * self.h();
        matvec(&self.audio_emb[ch * n..(ch + 1) * n], v)
    }

    /// _acoustic_frame: one frame of n_vq codes from the backbone's last hidden state.
    fn acoustic_frame(&mut self, hstate: &[f32], s: &Sampling, hist: &mut [Window], rng: &mut Rng) -> Res<(Vec<i64>, bool)> {
        let (h, n_vq, nl) = (self.h(), self.cfg.n_vq, self.cfg.local_layers);
        let hd = h / self.cfg.local_heads;
        let mut tok = Vec::with_capacity(2 * h);
        tok.extend_from_slice(hstate);
        tok.extend_from_slice(self.text_row(self.cfg.speech_start));
        let mut inputs: Vec<(String, SessionInputValue)> = vec![
            ("token_emb".into(), Tensor::from_array(([1usize, 2, h], tok))?.into()),
            ("position_ids".into(), Tensor::from_array(([1usize, 2], vec![0i64, 1]))?.into()),
        ];
        for i in 0..nl {
            let empty = || Tensor::from_array(([1usize, self.cfg.local_heads, 0, hd], Vec::<f32>::new()));
            inputs.push((format!("past_k_{i}"), empty()?.into()));
            inputs.push((format!("past_v_{i}"), empty()?.into()));
        }
        let (hidden, mut past) = run_split(&mut self.ac, inputs, nl)?;
        let slot0 = hidden[0..h].to_vec();
        let mut codes = Vec::with_capacity(n_vq);
        let c0 = sample(self.audio_logits(0, &hidden[h..2 * h]), s, &hist[0], rng);
        hist[0].add(c0 as i64);
        codes.push(c0 as i64);
        for ch in 1..n_vq {
            let emb = self.audio_row(ch - 1, *codes.last().unwrap() as usize).to_vec();
            let mut inputs: Vec<(String, SessionInputValue)> = vec![
                ("token_emb".into(), Tensor::from_array(([1usize, 1, h], emb))?.into()),
                ("position_ids".into(), Tensor::from_array(([1usize, 1], vec![ch as i64 + 1]))?.into()),
            ];
            for (i, (k, v)) in past.drain(..).enumerate() {
                inputs.push((format!("past_k_{i}"), k.into()));
                inputs.push((format!("past_v_{i}"), v.into()));
            }
            let (hidden, p2) = run_split(&mut self.ac, inputs, nl)?;
            past = p2;
            let c = sample(self.audio_logits(ch, &hidden[0..h]), s, &hist[ch], rng);
            hist[ch].add(c as i64);
            codes.push(c as i64);
        }
        let text_logits = matvec(&self.text_emb, &slot0);
        Ok((codes, argmax(&text_logits) == self.cfg.speech_end))
    }

    fn generate(&mut self, rows: &[i64], anchor: &[f32], max_frames: usize, s: &Sampling, rng: &mut Rng) -> Res<Vec<Vec<i64>>> {
        let (h, n_vq, layers) = (self.h(), self.cfg.n_vq, self.cfg.layers);
        let prompt = self.embed_rows(rows, anchor);
        let t_prompt = rows.len() / (n_vq + 1);
        let mut out = self.pre.run(ort::inputs!["inputs_embeds" => Tensor::from_array(([1usize, t_prompt, h], prompt))?])?;
        let (_, hid) = out[0].try_extract_tensor::<f32>()?;
        let mut hstate = hid[(t_prompt - 1) * h..t_prompt * h].to_vec();
        let mut past: Past = (0..layers)
            .map(|i| (out.remove(format!("present_k_{i}")).unwrap(), out.remove(format!("present_v_{i}")).unwrap()))
            .collect();
        drop(out);
        let mut hist: Vec<Window> = (0..n_vq).map(|_| Window::default()).collect();
        let mut frames = Vec::new();
        for t in 0..max_frames {
            let (codes, eos) = self.acoustic_frame(&hstate, s, &mut hist, rng)?;
            frames.push(codes.clone());
            if eos {
                break;
            }
            let mut slot = vec![self.cfg.speech_start as i64];
            slot.extend_from_slice(&codes);
            let se = self.embed_rows(&slot, anchor);
            let mut inputs: Vec<(String, SessionInputValue)> = vec![
                ("inputs_embeds".into(), Tensor::from_array(([1usize, 1, h], se))?.into()),
                ("position_ids".into(), Tensor::from_array(([1usize, 1], vec![(t_prompt + t) as i64]))?.into()),
            ];
            for (i, (k, v)) in past.drain(..).enumerate() {
                inputs.push((format!("past_k_{i}"), k.into()));
                inputs.push((format!("past_v_{i}"), v.into()));
            }
            let (hidden, p2) = run_split(&mut self.dec, inputs, layers)?;
            hstate = hidden;
            past = p2;
        }
        Ok(frames)
    }

    fn decode(&mut self, frames: &[Vec<i64>]) -> Res<Vec<f32>> {
        let t = frames.len();
        let codes: Vec<i32> = frames.iter().flatten().map(|&c| c as i32).collect();
        let out = self.codec.run(ort::inputs![
            "audio_codes" => Tensor::from_array(([1usize, t, self.cfg.n_vq], codes))?,
            "audio_code_lengths" => Tensor::from_array(([1usize], vec![t as i32]))?,
        ])?;
        let (shape, a) = out[0].try_extract_tensor::<f32>()?;
        let (c, n) = (shape[1] as usize, shape[2] as usize);
        Ok((0..n).map(|i| (0..c).map(|ch| a[ch * n + i]).sum::<f32>() / c as f32).collect())
    }

    /// One chunk of text to 48 kHz audio, as `OnnxV3LiteEngine.infer` with `babble_retries`
    /// retries of the babble guard. Returns (phonemes, ids, frames, audio, retries).
    fn synth_chunk(&mut self, text: &str, voice: Option<&str>, s: &Sampling, rng: &mut Rng, babble_retries: usize) -> Res<Chunk> {
        let ph = self.g2p.phonemize(text);
        let ids = self.tok.encode(&ph);
        let v = self.voices.get(voice).ok_or_else(|| format!("no voice {voice:?}; have {:?}", self.voices.names()))?;
        let rows = self.build_rows(&ids, v);
        let anchor = self.speaker_anchor(&v.speaker_emb);
        let cap = MAX_NEW_FRAMES.min(frames::max_expected_frames(&ph));
        let mut frames = self.generate(&rows, &anchor, cap, s, rng)?;
        if frames.is_empty() {
            return Ok(Chunk { ph, ids, frames, wav: Vec::new(), retries: 0 });
        }
        let mut wav = self.decode(&frames)?;
        let mut tries = 0;
        // Greedy decoding gives the same take every time: Python retries anyway, to no effect.
        if babble_retries > 0 && s.temperature > 0.0 {
            let mut best = audio::babble_suspect(&wav, SR, &ph, cap, frames.len());
            while best.bad && tries < babble_retries {
                let f2 = self.generate(&rows, &anchor, cap, s, rng)?;
                tries += 1;
                if f2.is_empty() {
                    continue;
                }
                let w2 = self.decode(&f2)?;
                let cand = audio::babble_suspect(&w2, SR, &ph, cap, f2.len());
                if audio::babble_prefer(cand, best) {
                    (frames, wav, best) = (f2, w2, cand);
                }
            }
        }
        Ok(Chunk { ph, ids, frames, wav, retries: tries })
    }

    /// Any length of text, as `Vieneu.infer`: chunks with gaps, one take per chunk with the
    /// babble guard, joined with pauses by the kind of boundary.
    pub(crate) fn synth_text(&mut self, text: &str, voice: Option<&str>, s: &Sampling, rng: &mut Rng) -> Res<(Vec<String>, Vec<chunk::Gap>, Vec<Chunk>, Vec<f32>)> {
        let (texts, gaps) = chunk::chunks_with_gaps(text, &self.g2p, chunk::MAX_CHARS, chunk::MIN_CHUNK_CHARS);
        let mut done = Vec::with_capacity(texts.len());
        for t in &texts {
            done.push(self.synth_chunk(t, voice, s, rng, audio::BABBLE_MAX_RETRIES)?);
        }
        let wavs: Vec<Vec<f32>> = done.iter().map(|c| c.wav.clone()).collect();
        let pauses: Vec<f64> = gaps.iter().map(|g| g.seconds()).collect();
        let wav = audio::join(&wavs, SR, &pauses);
        Ok((texts, gaps, done, wav))
    }
}

struct Chunk {
    ph: String,
    ids: Vec<u32>,
    frames: Vec<Vec<i64>>,
    wav: Vec<f32>,
    retries: usize,
}

pub(crate) const SR: usize = 48_000;

/// 16-bit PCM WAV, so every player opens it.
pub(crate) fn wav_bytes(audio: &[f32], sr: u32) -> Vec<u8> {
    let data: Vec<u8> = audio.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect();
    let mut h = Vec::with_capacity(44 + data.len());
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&sr.to_le_bytes());
    h.extend_from_slice(&(sr * 2).to_le_bytes());
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&(data.len() as u32).to_le_bytes());
    h.extend_from_slice(&data);
    h
}

fn write_wav(path: &Path, audio: &[f32], sr: u32) -> Res<()> {
    std::fs::write(path, wav_bytes(audio, sr))?;
    Ok(())
}

fn peak_rss_mb() -> f64 {
    #[repr(C)]
    struct Rusage {
        utime: [i64; 2],
        stime: [i64; 2],
        maxrss: i64,
        rest: [i64; 13],
    }
    unsafe extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut r = Rusage { utime: [0; 2], stime: [0; 2], maxrss: 0, rest: [0; 13] };
    unsafe { getrusage(0, &mut r) };
    r.maxrss as f64 / 1_048_576.0 // bytes on macOS
}

/// The data folder: `--data DIR`, else the folder above this binary's (`DIR/bin/archi-tts-lite`).
fn data_dir(flag: Option<String>) -> PathBuf {
    flag.map(PathBuf::from).unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent()?.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

const USAGE: &str = "usage: archi-tts-lite <command> [--data DIR] [options]
  serve [--port N] [--exit-with-stdin]   speech API on 127.0.0.1 (port 0: any free port)
  say TEXT | --file F [--voice V] [--out F.wav] [--sample SEED] [--temp T] | --greedy
  voices                                 the preset voices
  fetch                                  download the model files listed in DIR/models.json
  check CASES DIR | check-long CASES DIR  parity with the Python engine (see FINDINGS.md)
DIR holds lib/libonnxruntime.dylib, g2p/sea_g2p.bin, voices/voices_v3_turbo.json, model/, codec/;
--model --codec --ort --g2p --voices override one path each. --threads N (default 5).";

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    const COMMANDS: [&str; 6] = ["serve", "say", "voices", "fetch", "check", "check-long"];
    let Some(cmd_at) = args.iter().position(|a| COMMANDS.contains(&a.as_str())) else {
        eprintln!("{USAGE}");
        std::process::exit(64);
    };
    let data = data_dir(flag("--data"));
    if args[cmd_at] == "fetch" {
        if let Err(e) = fetch::fetch(&data) {
            println!("{}", serde_json::json!({"stage": "error", "message": e.to_string()}));
            std::process::exit(1);
        }
        return Ok(());
    }
    let path = |name: &str, default: PathBuf| flag(name).map(PathBuf::from).unwrap_or(default);
    let paths = Paths {
        model: path("--model", data.join("model")),
        codec: path("--codec", data.join("codec")),
        ort: path("--ort", data.join("lib/libonnxruntime.dylib")),
        g2p: path("--g2p", data.join("g2p/sea_g2p.bin")),
        voices: path("--voices", data.join("voices/voices_v3_turbo.json")),
        threads: flag("--threads").and_then(|s| s.parse().ok()).unwrap_or(5),
        arena: !args.iter().any(|a| a == "--no-arena"),
    };
    if args[cmd_at] == "voices" {
        // The voices file alone: no model loaded, so a host app can list voices cheaply.
        let n_vq = Config::from_file(&paths.model.join("config.json")).map(|c| c.n_vq).unwrap_or(16);
        let voices = Voices::from_file(&paths.voices, n_vq)?;
        let default = voices.get(None).map(|v| v.id.clone()).unwrap_or_default();
        if args.iter().any(|a| a == "--json") {
            let list: Vec<serde_json::Value> = voices
                .list()
                .iter()
                .map(|v| serde_json::json!({"id": v.id, "name": v.name, "gender": v.gender, "region": v.region,
                                            "style": v.style, "description": v.description, "featured": v.featured}))
                .collect();
            println!("{}", serde_json::json!({"voices": list, "default": default}));
        } else {
            for v in voices.list() {
                println!("{:<16} {}{}", v.id, v.name, if v.id == default { " (default)" } else { "" });
            }
        }
        return Ok(());
    }
    let t0 = Instant::now();
    let mut tts = Tts::load(&paths).map_err(|e| format!("cannot load the model from {}: {e}", data.display()))?;
    eprintln!("load {:.2}s", t0.elapsed().as_secs_f64());
    if args[cmd_at] == "serve" {
        let port = flag("--port").and_then(|p| p.parse().ok()).unwrap_or(0);
        server::serve(tts, port, args.iter().any(|a| a == "--exit-with-stdin"))?;
        return Ok(());
    }

    match args[cmd_at].as_str() {
        "say" => {
            // The text, or `--file PATH` for a long one.
            let text = match flag("--file") {
                Some(f) => std::fs::read_to_string(f)?,
                None => args[cmd_at + 1].clone(),
            };
            // Sampled like the server by default (a new take each run); --greedy for parity runs.
            let greedy = args.iter().any(|a| a == "--greedy");
            let seed: u64 = flag("--sample").and_then(|s| s.parse().ok()).unwrap_or_else(|| {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
            });
            let temp: f32 = flag("--temp").and_then(|s| s.parse().ok()).unwrap_or(0.8);
            let s = Sampling { temperature: if greedy { 0.0 } else { temp }, top_k: 25, top_p: 0.95, rep_pen: 1.2 };
            let mut rng = Rng(seed | 1);
            let t = Instant::now();
            let (texts, gaps, done, wav) = tts.synth_text(&text, flag("--voice").as_deref(), &s, &mut rng)?;
            for (i, (t, c)) in texts.iter().zip(&done).enumerate() {
                let retry = if c.retries > 0 { format!(", {} retries", c.retries) } else { String::new() };
                let gap = gaps.get(i).map(|g| format!(" → {}", g.name())).unwrap_or_default();
                eprintln!("[{i}] {} frames{retry}: {t}{gap}", c.frames.len());
            }
            eprintln!("{} chunks, {:.2}s audio in {:.2}s", texts.len(), wav.len() as f64 / SR as f64, t.elapsed().as_secs_f64());
            let out = flag("--out").unwrap_or_else(|| "out.wav".into());
            write_wav(Path::new(&out), &wav, SR as u32)?;
            eprintln!("wrote {out}");
        }
        "check-long" => {
            // cases.jsonl: {name, voice, text, chunks, gaps, phonemes}; <dir>/<name>.f32 holds the
            // audio of Python's Vieneu.infer, greedy.
            let cases = std::fs::read_to_string(&args[cmd_at + 1])?;
            let dir = PathBuf::from(&args[cmd_at + 2]);
            let s = Sampling { temperature: 0.0, top_k: 25, top_p: 0.95, rep_pen: 1.2 };
            let mut rng = Rng(1);
            let (mut n, mut all_ok, mut t_total, mut audio_total) = (0, 0, 0.0, 0.0);
            for line in cases.lines() {
                let c: serde_json::Value = serde_json::from_str(line)?;
                let strs = |k: &str| -> Vec<String> { c[k].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect() };
                let name = c["name"].as_str().unwrap();
                n += 1;
                let t = Instant::now();
                let (texts, gaps, done, wav) = tts.synth_text(c["text"].as_str().unwrap(), c["voice"].as_str(), &s, &mut rng)?;
                let secs = t.elapsed().as_secs_f64();
                t_total += secs;
                audio_total += wav.len() as f64 / SR as f64;
                let gap_names: Vec<String> = gaps.iter().map(|g| g.name().to_string()).collect();
                let phs: Vec<String> = done.iter().map(|d| d.ph.clone()).collect();
                let want_wav: Vec<f32> = std::fs::read(dir.join(format!("{name}.f32")))?
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                let audio = if wav.len() != want_wav.len() {
                    format!("length {} vs {}", wav.len(), want_wav.len())
                } else {
                    let d = wav.iter().zip(&want_wav).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
                    if d == 0.0 { "ok".into() } else { format!("diff {d:.1e}") }
                };
                let ok = [texts == strs("chunks"), gap_names == strs("gaps"), phs == strs("phonemes")];
                if ok.iter().all(|x| *x) && audio == "ok" {
                    all_ok += 1;
                }
                println!(
                    "{name:>3} chunks {} gaps {} phon {} audio {audio}  {} chunks, {:.1}s audio in {:.1}s",
                    mark(ok[0]),
                    mark(ok[1]),
                    mark(ok[2]),
                    texts.len(),
                    wav.len() as f64 / SR as f64,
                    secs
                );
                if !ok[0] {
                    println!("    rust:   {texts:?}\n    python: {:?}", strs("chunks"));
                }
            }
            println!("{all_ok} / {n} texts identical end to end; {audio_total:.1}s audio in {t_total:.1}s (RTF {:.2})", t_total / audio_total);
        }
        "check" => {
            // cases.tsv: name<TAB>voice<TAB>text<TAB>phonemes<TAB>ids<TAB>cap; <codes dir>/<name>.i64
            // holds Python's greedy codes and <name>.f32 its audio.
            let cases = std::fs::read_to_string(&args[cmd_at + 1])?;
            let dir = PathBuf::from(&args[cmd_at + 2]);
            let s = Sampling { temperature: 0.0, top_k: 25, top_p: 0.95, rep_pen: 1.2 };
            let mut rng = Rng(1);
            let (mut n, mut all_ok, mut t_total, mut audio_total) = (0, 0, 0.0, 0.0);
            for line in cases.lines() {
                let f: Vec<&str> = line.split('\t').collect();
                let (name, voice, text, want_ph, want_ids, want_cap) = (f[0], f[1], f[2], f[3], f[4], f[5]);
                n += 1;
                let t = Instant::now();
                let Chunk { ph, ids, frames, wav, .. } = tts.synth_chunk(text, Some(voice), &s, &mut rng, 0)?;
                let secs = t.elapsed().as_secs_f64();
                t_total += secs;
                audio_total += wav.len() as f64 / 48000.0;
                let ids_s: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
                let cap = frames::max_expected_frames(&ph);
                let want_codes: Vec<i64> = std::fs::read(dir.join(format!("{name}.i64")))?
                    .chunks_exact(8)
                    .map(|c| i64::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                let want_wav: Vec<f32> = std::fs::read(dir.join(format!("{name}.f32")))?
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                let codes: Vec<i64> = frames.iter().flatten().copied().collect();
                let margins = std::mem::take(&mut *MARGINS.lock().unwrap());
                if let Some(at) = codes.iter().zip(&want_codes).position(|(a, b)| a != b) {
                    let (f, ch) = (at / tts.cfg.n_vq, at % tts.cfg.n_vq);
                    let mut sorted: Vec<f32> = margins.clone();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    println!(
                        "    first difference: frame {f}, codebook {ch}; margin there {:.2e} (smallest margin of the take {:.2e}, median {:.2e})",
                        margins[at], sorted[0], sorted[sorted.len() / 2]
                    );
                }
                let wav_diff = if wav.len() == want_wav.len() {
                    wav.iter().zip(&want_wav).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max)
                } else {
                    f32::INFINITY
                };
                let ok = [ph == want_ph, ids_s.join(" ") == want_ids, cap.to_string() == want_cap, codes == want_codes, wav_diff == 0.0];
                if ok.iter().all(|x| *x) {
                    all_ok += 1;
                }
                println!(
                    "{name:>3} {voice:<12} phon {} ids {} cap {} codes {} audio {}  {:>3} frames {:.2}s audio in {:.2}s",
                    mark(ok[0]),
                    mark(ok[1]),
                    mark(ok[2]),
                    mark(ok[3]),
                    if ok[4] { "ok".to_string() } else { format!("diff {wav_diff:.1e}") },
                    frames.len(),
                    wav.len() as f64 / 48000.0,
                    secs
                );
            }
            println!("{all_ok} / {n} cases identical end to end; {audio_total:.1}s audio in {t_total:.1}s (RTF {:.2})", t_total / audio_total);
        }
        _ => unreachable!(),
    }
    eprintln!("peak RSS {:.0} MB", peak_rss_mb());
    Ok(())
}

fn mark(ok: bool) -> &'static str {
    if ok { "ok" } else { "DIFF" }
}
