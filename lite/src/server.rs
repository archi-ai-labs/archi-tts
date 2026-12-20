//! `archi-tts-lite serve`: the same speech API as archi-tts's Python web server (`--api-only`), so a
//! host app can run either one: GET /api/health, GET /v1/models, GET /v1/audio/voices,
//! POST /v1/audio/speech {input, voice?, speed?, response_format?} → audio/wav.
//!
//! Standard library only, loopback only, one synthesis at a time (the model is one process-wide
//! session set; a second request waits up to 55 s, then gets 503). Port 0 takes a free port; the line
//! "archi-tts-lite listening on PORT" on stdout says which, once it accepts connections. With
//! `--exit-with-stdin` the server exits when its stdin closes, so it never outlives the app that
//! started it.

use std::io::{self, BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{Rng, Sampling, Tts};

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 256 * 1024;
const SPEECH_MAX_CHARS: usize = 4096; // OpenAI's own limit for /v1/audio/speech
const SPEECH_WAIT: Duration = Duration::from_secs(55); // under the 60 s most clients give up at
pub const MODEL_ID: &str = "archi-tts";

pub fn serve(tts: Tts, port: u16, exit_with_stdin: bool) -> io::Result<()> {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("archi-tts-lite: port {port} is taken ({e})");
            std::process::exit(2);
        }
    };
    let port = listener.local_addr()?.port();
    if exit_with_stdin {
        std::thread::spawn(|| {
            let mut sink = Vec::new();
            let _ = io::stdin().lock().read_until(0, &mut sink); // returns at EOF: the host is gone
            std::process::exit(0);
        });
    }
    let tts = Arc::new(Mutex::new(tts));
    println!("archi-tts-lite listening on {port}");
    io::stdout().flush()?;
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        let tts = tts.clone();
        std::thread::spawn(move || {
            if let Err(e) = handle(&tts, stream) {
                if !matches!(e.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset) {
                    eprintln!("archi-tts-lite: {e}");
                }
            }
        });
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

/// Reads one request; None for a malformed one (answered 400 by the caller).
fn read_request(stream: &mut TcpStream) -> io::Result<Option<Request>> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Ok(None);
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, target) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default());
    let path = target.split('?').next().unwrap_or_default().to_string();
    let mut length = 0usize;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "content-length" {
            length = match v.parse() {
                Ok(n) => n,
                Err(_) => return Ok(None),
            };
        } else if k == "transfer-encoding" && !v.eq_ignore_ascii_case("identity") {
            return Ok(None); // chunked bodies: not needed by any client of this API
        }
    }
    if length > MAX_BODY {
        return Ok(None);
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok(Some(Request { method, path, body }))
}

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "",
    };
    let retry = if status == 503 { "Retry-After: 2\r\n" } else { "" };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{retry}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

fn respond_json(stream: &mut TcpStream, status: u16, v: &Value) -> io::Result<()> {
    respond(stream, status, "application/json", v.to_string().as_bytes())
}

/// OpenAI's error shape, as the Python server sends it.
fn error(stream: &mut TcpStream, status: u16, message: &str, kind: &str) -> io::Result<()> {
    respond_json(stream, status, &json!({"error": {"message": message, "type": kind}}))
}

fn handle(tts: &Mutex<Tts>, mut stream: TcpStream) -> io::Result<()> {
    let Some(req) = read_request(&mut stream)? else {
        return error(&mut stream, 400, "Malformed request.", "invalid_request_error");
    };
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/health") => {
            // Answered even while a synthesis runs: the host polls this.
            let busy = tts.try_lock().is_err();
            let (voices, default) = match tts.try_lock() {
                Ok(t) => (Some(t.voices.list().len()), t.voices.get(None).map(|v| v.id.clone())),
                Err(_) => (None, None),
            };
            respond_json(
                &mut stream,
                200,
                &json!({"ok": true, "engine": "archi-tts-lite", "version": env!("CARGO_PKG_VERSION"),
                        "busy": busy, "voices": voices, "default": default}),
            )
        }
        ("GET", "/v1/models") => respond_json(
            &mut stream,
            200,
            &json!({"object": "list", "data": [{"id": MODEL_ID, "object": "model", "owned_by": "archi-tts"}]}),
        ),
        ("GET", "/v1/audio/voices") => {
            let Some(t) = lock(tts) else {
                return error(&mut stream, 503, "archi-tts is busy with another job; try again shortly.", "server_busy");
            };
            let voices: Vec<Value> = t
                .voices
                .list()
                .iter()
                .map(|v| {
                    let gender = match v.gender.as_str() {
                        "female" => "nữ",
                        "male" => "nam",
                        g => g,
                    };
                    let label = if gender.is_empty() || v.region.is_empty() {
                        v.name.clone()
                    } else {
                        format!("{} ({gender}, {})", v.name, v.region)
                    };
                    json!({"id": v.id, "name": label, "gender": v.gender, "region": v.region,
                           "style": v.style, "description": v.description, "featured": v.featured})
                })
                .collect();
            let default = t.voices.get(None).map(|v| v.id.clone());
            respond_json(&mut stream, 200, &json!({"voices": voices, "default": default}))
        }
        ("POST", "/v1/audio/speech") => speech(tts, &mut stream, &req.body),
        (_, "/api/health" | "/v1/models" | "/v1/audio/voices" | "/v1/audio/speech") => {
            error(&mut stream, 405, "Method not allowed.", "invalid_request_error")
        }
        _ => error(&mut stream, 404, "Not found.", "invalid_request_error"),
    }
}

/// The model, waiting up to SPEECH_WAIT for a synthesis already running.
fn lock(tts: &Mutex<Tts>) -> Option<std::sync::MutexGuard<'_, Tts>> {
    let deadline = Instant::now() + SPEECH_WAIT;
    loop {
        match tts.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
}

fn speech(tts: &Mutex<Tts>, stream: &mut TcpStream, body: &[u8]) -> io::Result<()> {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return error(stream, 400, "Body must be a JSON object.", "invalid_request_error");
    };
    if !body.is_object() {
        return error(stream, 400, "Body must be a JSON object.", "invalid_request_error");
    }
    let text = body["input"].as_str().unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return error(stream, 400, "'input' is empty.", "invalid_request_error");
    }
    if text.chars().count() > SPEECH_MAX_CHARS {
        return error(stream, 400, &format!("'input' is longer than {SPEECH_MAX_CHARS} characters."), "invalid_request_error");
    }
    match body["response_format"].as_str() {
        None | Some("wav") => {}
        Some(f) => return error(stream, 400, &format!("response_format '{f}' is not supported; use 'wav'."), "invalid_request_error"),
    }
    if let Some(speed) = body["speed"].as_f64() {
        if (speed - 1.0).abs() > 1e-6 {
            return error(stream, 400, "archi-tts-lite reads at speed 1.0 only; the Python edition changes speed.", "invalid_request_error");
        }
    }
    let voice = body["voice"].as_str().map(str::to_string);
    let Some(mut t) = lock(tts) else {
        return error(stream, 503, "archi-tts is busy with another job; try again shortly.", "server_busy");
    };
    if t.voices.get(voice.as_deref()).is_none() {
        let have: Vec<String> = t.voices.list().iter().map(|v| v.id.clone()).collect();
        return error(stream, 400, &format!("Unknown voice '{}'. Voices: {}.", voice.unwrap_or_default(), have.join(", ")), "invalid_request_error");
    }
    // vieneu's own defaults for natural speech.
    let s = Sampling { temperature: 0.8, top_k: 25, top_p: 0.95, rep_pen: 1.2 };
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let mut rng = Rng(seed | 1);
    let started = Instant::now();
    match t.synth_text(&text, voice.as_deref(), &s, &mut rng) {
        Ok((_, _, _, wav)) => {
            drop(t);
            eprintln!(
                "archi-tts-lite: {} chars → {:.1} s of audio in {:.1} s",
                text.chars().count(),
                wav.len() as f64 / crate::SR as f64,
                started.elapsed().as_secs_f64()
            );
            respond(stream, 200, "audio/wav", &crate::wav_bytes(&wav, crate::SR as u32))
        }
        Err(e) => error(stream, 500, &format!("Synthesis failed: {e}"), "server_error"),
    }
}
