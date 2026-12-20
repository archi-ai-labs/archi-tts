//! `archi-tts-lite fetch`: download the model files listed in `<data>/models.json`, each pinned to a
//! repository revision and checked against its SHA-256. A file already in place and correct is kept;
//! one already in the Hugging Face cache (archi-tts's Python edition puts them there) is copied from
//! it, which on APFS is a clone and costs no space; the rest come over HTTPS through /usr/bin/curl,
//! resuming a partial download.
//!
//! Progress goes to stdout as JSON lines, for a host app to show:
//!   {"stage":"check"|"download"|"verify","file":"model/x.onnx","done":BYTES,"total":BYTES}
//!   {"stage":"done","total":BYTES}  or  {"stage":"error","message":"..."} (exit status 1)
//! `done` and `total` count every file of the list, so done/total is the whole job.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

pub struct Entry {
    pub dest: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// (repo, revision, path in repo), to look for the file in the Hugging Face cache.
    pub hf: Option<(String, String, String)>,
}

pub fn read_manifest(data: &Path) -> Res<Vec<Entry>> {
    let m: Value = serde_json::from_str(&fs::read_to_string(data.join("models.json"))?)?;
    let mut out = Vec::new();
    for f in m["files"].as_array().ok_or("models.json: no files")? {
        let s = |k: &str| f[k].as_str().map(str::to_string).ok_or_else(|| format!("models.json: a file has no {k}"));
        let dest = s("dest")?;
        // Only plain relative paths inside the data folder.
        if dest.starts_with('/') || dest.split('/').any(|p| p == ".." || p.is_empty()) {
            return Err(format!("models.json: bad dest {dest}").into());
        }
        let hf = match (f["repo"].as_str(), f["revision"].as_str(), f["path"].as_str()) {
            (Some(r), Some(v), Some(p)) => Some((r.to_string(), v.to_string(), p.to_string())),
            _ => None,
        };
        out.push(Entry { dest, url: s("url")?, size: f["size"].as_u64().ok_or("models.json: a file has no size")?, sha256: s("sha256")?, hf });
    }
    Ok(out)
}

fn emit(v: Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

/// SHA-256 of a file, reporting progress as it reads.
fn sha256_file(path: &Path, mut on: impl FnMut(u64)) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n_total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        n_total += n as u64;
        on(n_total);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn hf_cache_file(hf: &(String, String, String)) -> Option<PathBuf> {
    let root = std::env::var_os("HF_HUB_CACHE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HF_HOME").map(|h| PathBuf::from(h).join("hub")))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/huggingface/hub")))?;
    let p = root.join(format!("models--{}", hf.0.replace('/', "--"))).join("snapshots").join(&hf.1).join(&hf.2);
    p.is_file().then_some(p)
}

/// Is `path` this entry, by size then hash (progress counted from `base`)?
fn matches(path: &Path, e: &Entry, base: u64, total: u64, stage: &str) -> bool {
    if fs::metadata(path).map(|m| m.len()).ok() != Some(e.size) {
        return false;
    }
    let mut last = 0u64;
    let sum = sha256_file(path, |n| {
        if n - last >= 32 << 20 || n == e.size {
            last = n;
            emit(json!({"stage": stage, "file": e.dest, "done": base + n, "total": total}));
        }
    });
    sum.map(|s| s == e.sha256).unwrap_or(false)
}

pub fn fetch(data: &Path) -> Res<()> {
    let entries = read_manifest(data)?;
    let total: u64 = entries.iter().map(|e| e.size).sum();
    let mut base = 0u64;
    for e in &entries {
        let dest = data.join(&e.dest);
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        if matches(&dest, e, base, total, "check") {
            base += e.size;
            continue;
        }
        let part = dest.with_extension(format!("{}.part", dest.extension().and_then(|x| x.to_str()).unwrap_or("")));
        let cached = e.hf.as_ref().and_then(hf_cache_file);
        let from_cache = match cached {
            Some(c) => {
                // A copy is whole or wrong; a wrong one must not be resumed by curl.
                let ok = fs::copy(&c, &part).is_ok() && matches(&part, e, base, total, "check");
                if !ok {
                    let _ = fs::remove_file(&part);
                }
                ok
            }
            None => false,
        };
        if !from_cache {
            if fs::metadata(&part).map(|m| m.len() > e.size).unwrap_or(false) {
                fs::remove_file(&part)?;
            }
            // First try resumes what an earlier run left; if that does not check out, once more from zero.
            let mut ok = false;
            for _ in 0..2 {
                download(e, &part, base, total)?;
                if matches(&part, e, base, total, "verify") {
                    ok = true;
                    break;
                }
                let _ = fs::remove_file(&part);
            }
            if !ok {
                return Err(format!("{}: the download does not match its SHA-256", e.dest).into());
            }
        }
        fs::rename(&part, &dest)?;
        base += e.size;
    }
    emit(json!({"stage": "done", "total": total}));
    Ok(())
}

/// curl to `part`, resuming what is there; progress from the file's size twice a second.
fn download(e: &Entry, part: &Path, base: u64, total: u64) -> Res<()> {
    if !e.url.starts_with("https://") && !e.url.starts_with("file://") {
        return Err(format!("{}: only https:// downloads", e.dest).into());
    }
    let have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if have == e.size {
        return Ok(()); // a whole file waiting for its check
    }
    let mut cmd = Command::new("/usr/bin/curl");
    // -q first, so ~/.curlrc changes nothing; --fail so an error page is never saved as the model.
    cmd.args(["-q", "--fail", "--location", "--silent", "--show-error", "--retry", "3", "--connect-timeout", "20"]);
    if have > 0 {
        cmd.args(["--continue-at", "-"]);
    }
    cmd.arg("--output").arg(part).arg(&e.url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (stop, part, dest) = (stop.clone(), part.to_path_buf(), e.dest.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let n = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                emit(json!({"stage": "download", "file": dest, "done": base + n, "total": total}));
                std::thread::sleep(Duration::from_millis(500));
            }
        })
    };
    let mut err = String::new();
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_string(&mut err);
    }
    let status = child.wait()?;
    stop.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    if !status.success() {
        return Err(format!("{}: download failed ({})", e.dest, err.trim()).into());
    }
    Ok(())
}
