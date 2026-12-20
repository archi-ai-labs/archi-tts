//! Model files read natively: `config.json`, `vieneu_v3_heads.npz` (an uncompressed zip of .npy
//! arrays) and VieNeu's preset voices (`voices_v3_turbo.json`: speaker embedding + reference codes).

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

// ── config.json ──────────────────────────────────────────────────────────────────────────

pub struct Config {
    pub n_vq: usize,
    pub hidden: usize,
    pub layers: usize,
    pub local_layers: usize,
    pub local_heads: usize,
    pub audio_pad: i64,
    pub audio_vocab: usize,
    pub text_prompt_start: u32,
    pub text_prompt_end: u32,
    pub speech_start: usize,
    pub speech_end: usize,
    pub ref_slot: i64,
    #[allow(dead_code)] // the text head is sized from the npz
    pub text_vocab: usize,
    pub default_style: u32,
}

impl Config {
    pub fn from_file(path: &Path) -> Res<Self> {
        let c: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let u = |k: &str| c[k].as_u64().ok_or_else(|| format!("config.json: no {k}"));
        Ok(Config {
            n_vq: u("n_vq")? as usize,
            hidden: u("hidden_size")? as usize,
            layers: u("num_hidden_layers")? as usize,
            local_layers: c["local_num_hidden_layers"].as_u64().unwrap_or(1) as usize,
            local_heads: c["local_num_attention_heads"].as_u64().unwrap_or(8) as usize,
            audio_pad: u("audio_pad_token_id")? as i64,
            audio_vocab: u("audio_vocab_size")? as usize,
            text_prompt_start: u("text_prompt_start_token_id")? as u32,
            text_prompt_end: u("text_prompt_end_token_id")? as u32,
            speech_start: u("speech_generation_start_token_id")? as usize,
            speech_end: u("speech_generation_end_token_id")? as usize,
            ref_slot: u("audio_ref_slot_token_id")? as i64,
            text_vocab: u("text_vocab_size")? as usize,
            default_style: c["default_style_token_id"].as_u64().unwrap_or(16) as u32,
        })
    }
}

// ── .npz ─────────────────────────────────────────────────────────────────────────────────

#[allow(dead_code)] // shape is kept for checks a real port will add
pub struct Array {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

fn u16le(b: &[u8], o: usize) -> usize {
    u16::from_le_bytes([b[o], b[o + 1]]) as usize
}
fn u32le(b: &[u8], o: usize) -> u64 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as u64
}
fn u64le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

/// Read every float32 array of an .npz written by `np.savez` (stored, not deflated; numpy
/// writes zip64 records, so sizes and offsets may sit in the zip64 extra field).
pub fn read_npz(path: &Path) -> Res<HashMap<String, Array>> {
    let b = std::fs::read(path)?;
    // End of central directory: the last "PK\x05\x06".
    let eocd = (0..b.len().saturating_sub(21)).rev().find(|&i| b[i..i + 4] == *b"PK\x05\x06").ok_or("npz: no end record")?;
    let mut entries = u16le(&b, eocd + 10) as u64;
    let mut cd = u32le(&b, eocd + 16);
    if cd == 0xFFFF_FFFF || entries == 0xFFFF {
        // zip64 end record, found through its locator right before the EOCD.
        let loc = eocd - 20;
        if b[loc..loc + 4] != *b"PK\x06\x07" {
            return Err("npz: no zip64 locator".into());
        }
        let z = u64le(&b, loc + 8) as usize;
        entries = u64le(&b, z + 32);
        cd = u64le(&b, z + 48);
    }
    let mut out = HashMap::new();
    let mut p = cd as usize;
    for _ in 0..entries {
        if b[p..p + 4] != *b"PK\x01\x02" {
            return Err("npz: bad central directory".into());
        }
        if u16le(&b, p + 10) != 0 {
            return Err("npz: compressed entries are not supported (use np.savez, not savez_compressed)".into());
        }
        let mut csize = u32le(&b, p + 20);
        let mut usize_ = u32le(&b, p + 24);
        let (nlen, xlen, clen) = (u16le(&b, p + 28), u16le(&b, p + 30), u16le(&b, p + 32));
        let mut off = u32le(&b, p + 42);
        let name = String::from_utf8(b[p + 46..p + 46 + nlen].to_vec())?;
        // zip64 extra: the fields that were 0xFFFFFFFF, in order usize, csize, offset.
        let mut x = p + 46 + nlen;
        let xend = x + xlen;
        while x + 4 <= xend {
            let (id, len) = (u16le(&b, x), u16le(&b, x + 2));
            if id == 1 {
                let mut q = x + 4;
                if usize_ == 0xFFFF_FFFF {
                    usize_ = u64le(&b, q);
                    q += 8;
                }
                if csize == 0xFFFF_FFFF {
                    csize = u64le(&b, q);
                    q += 8;
                }
                if off == 0xFFFF_FFFF {
                    off = u64le(&b, q);
                }
            }
            x += 4 + len;
        }
        let lh = off as usize;
        let data_at = lh + 30 + u16le(&b, lh + 26) + u16le(&b, lh + 28);
        let npy = &b[data_at..data_at + csize as usize];
        let key = name.trim_end_matches(".npy").to_string();
        out.insert(key, parse_npy(npy)?);
        p += 46 + nlen + xlen + clen;
    }
    Ok(out)
}

/// A little-endian float32 .npy in C order.
fn parse_npy(b: &[u8]) -> Res<Array> {
    if &b[..6] != b"\x93NUMPY" {
        return Err("npy: bad magic".into());
    }
    let (hlen, start) = if b[6] == 1 { (u16le(b, 8), 10) } else { (u32le(b, 8) as usize, 12) };
    let header = std::str::from_utf8(&b[start..start + hlen])?;
    if !header.contains("'descr': '<f4'") || header.contains("'fortran_order': True") {
        return Err(format!("npy: only little-endian float32 in C order is supported: {header}").into());
    }
    let shape_s = header.split("'shape': (").nth(1).and_then(|s| s.split(')').next()).ok_or("npy: no shape")?;
    let shape: Vec<usize> = shape_s.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    let data = b[start + hlen..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    Ok(Array { shape, data })
}

// ── preset voices ────────────────────────────────────────────────────────────────────────

pub struct Voice {
    /// ASCII id, stable across releases: "Ngọc Huyền" → "ngoc_huyen" (archi-tts's voice ids).
    pub id: String,
    pub name: String,
    pub gender: String,
    pub region: String,
    pub style: String,
    pub description: String,
    /// The editors' picks, 1 first; None for the rest.
    pub featured: Option<u64>,
    pub speaker_emb: Vec<f32>,
    /// (frames × n_vq), row-major
    pub codes: Vec<i64>,
}

pub struct Voices {
    pub default: String,
    presets: HashMap<String, Voice>,
    /// alias or id → preset name
    aliases: HashMap<String, String>,
}

/// "Ngọc Huyền" → "ngoc_huyen": accents dropped, đ → d, words joined by "_".
pub fn voice_id(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let plain: String = name
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            c => c,
        })
        .collect();
    plain
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// A trailing frame the codec encoder padded (codebook 0 == 455) is dropped on load, as
/// vieneu_utils.core_utils.strip_encoder_pad_frame does.
const ENCODER_PAD_CODE: i64 = 455;

impl Voices {
    pub fn from_file(path: &Path, n_vq: usize) -> Res<Self> {
        let d: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let mut presets = HashMap::new();
        let mut aliases = HashMap::new();
        for (name, v) in d["presets"].as_object().ok_or("voices: no presets")? {
            let Some(emb) = v["speaker_emb"].as_array() else { continue };
            // json floats are f64; numpy's astype(float32) rounds to nearest, as `as f32` does.
            let speaker_emb = emb.iter().map(|x| x.as_f64().unwrap() as f32).collect();
            let mut codes: Vec<i64> = Vec::new();
            let mut frames = 0;
            if let Some(rows) = v["codes"].as_array() {
                for r in rows {
                    let r = r.as_array().ok_or("voices: codes must be frames × n_vq")?;
                    if r.len() != n_vq {
                        return Err(format!("voices: {name}: a frame has {} codes, want {n_vq}", r.len()).into());
                    }
                    codes.extend(r.iter().map(|c| c.as_i64().unwrap()));
                    frames += 1;
                }
                if frames > 1 && codes[(frames - 1) * n_vq] == ENCODER_PAD_CODE {
                    codes.truncate((frames - 1) * n_vq);
                }
            }
            for a in v["aliases"].as_array().into_iter().flatten() {
                if let Some(a) = a.as_str() {
                    if a != name {
                        aliases.insert(a.to_string(), name.clone());
                    }
                }
            }
            let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            let id = voice_id(name);
            if id != *name {
                aliases.insert(id.clone(), name.clone());
            }
            presets.insert(
                name.clone(),
                Voice {
                    id,
                    name: name.clone(),
                    gender: text("gender"),
                    region: text("region"),
                    style: text("style"),
                    description: text("description"),
                    featured: v["featured"].as_u64(),
                    speaker_emb,
                    codes,
                },
            );
        }
        let default = d["default_voice"].as_str().ok_or("voices: no default_voice")?.to_string();
        Ok(Voices { default, presets, aliases })
    }

    /// A preset by name, id or alias (a real name wins); None, "" or "default" picks the default.
    pub fn get(&self, name: Option<&str>) -> Option<&Voice> {
        let n = match name.map(str::trim) {
            None | Some("") => self.default.as_str(),
            Some(n) if n.eq_ignore_ascii_case("default") => self.default.as_str(),
            Some(n) => n,
        };
        self.presets.get(n).or_else(|| self.aliases.get(n).and_then(|t| self.presets.get(t)))
    }

    /// Editors' picks in their order, then the rest by name.
    pub fn list(&self) -> Vec<&Voice> {
        let mut v: Vec<&Voice> = self.presets.values().collect();
        v.sort_by(|a, b| (a.featured.unwrap_or(u64::MAX), &a.name).cmp(&(b.featured.unwrap_or(u64::MAX), &b.name)));
        v
    }

    pub fn names(&self) -> Vec<&str> {
        self.list().iter().map(|v| v.name.as_str()).collect()
    }
}
