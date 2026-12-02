# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy>=1.26"]
# ///
"""Compose the background music in code (no samples, no licence questions).

Calm, unhurried bed for a product walkthrough: A minor pentatonic, 84 BPM, four chords
(Am, F, C, G), a soft pad, a plucked zither-like arpeggio, a light kick and shaker, and a
simple reverb. Writes public/music.mp3 (via ffmpeg). Run: uv run scripts/music.py [--seconds 75]
"""

from __future__ import annotations

import argparse
import subprocess
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SR = 48000
BPM = 84
BEAT = 60 / BPM
rng = np.random.default_rng(7)


def note_hz(midi: float) -> float:
    return 440.0 * 2 ** ((midi - 69) / 12)


def env(n: int, attack: float, release: float) -> np.ndarray:
    a, r = int(attack * SR), int(release * SR)
    e = np.ones(n)
    if a:
        e[:a] = np.linspace(0, 1, a) ** 2
    if r:
        e[-r:] *= np.linspace(1, 0, r) ** 2
    return e


def pad(midis: list[int], seconds: float) -> np.ndarray:
    """Warm pad: detuned sines with a little 2nd and 3rd harmonic, slow swell."""
    n = int(seconds * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for m in midis:
        f = note_hz(m)
        for det in (-0.12, 0.0, 0.12):
            ff = f * 2 ** (det / 12)
            ph = rng.uniform(0, 2 * np.pi)
            out += np.sin(2 * np.pi * ff * t + ph) + 0.18 * np.sin(4 * np.pi * ff * t + ph) + 0.06 * np.sin(6 * np.pi * ff * t)
    out *= 1 + 0.08 * np.sin(2 * np.pi * 0.21 * t)  # slow breathing
    return out / (len(midis) * 3) * env(n, 1.2, 1.6)


def pluck(midi: int, seconds: float) -> np.ndarray:
    """Karplus-Strong string: reads like a đàn tranh pluck."""
    n = int(seconds * SR)
    f = note_hz(midi)
    period = int(SR / f)
    buf = rng.uniform(-1, 1, period)
    out = np.zeros(n)
    for i in range(n):
        j = i % period
        out[i] = buf[j]
        buf[j] = 0.996 * 0.5 * (buf[j] + buf[(j + 1) % period])
    return out * env(n, 0.002, 0.3)


def kick(seconds: float = 0.4) -> np.ndarray:
    n = int(seconds * SR)
    t = np.arange(n) / SR
    f = 110 * np.exp(-t * 18) + 45
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 9)


def shaker(seconds: float = 0.12) -> np.ndarray:
    n = int(seconds * SR)
    noise = np.diff(rng.uniform(-1, 1, n + 1))  # crude high-pass
    return noise * np.exp(-np.arange(n) / SR * 40)


def reverb(x: np.ndarray, seconds: float = 2.4, mix: float = 0.28) -> np.ndarray:
    n = int(seconds * SR)
    ir = rng.standard_normal(n) * np.exp(-np.arange(n) / SR * 3.2)
    ir[: int(0.02 * SR)] = 0  # pre-delay
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    wet = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(ir, size), size)[: len(x)]
    wet /= np.max(np.abs(wet)) + 1e-9
    return (1 - mix) * x + mix * wet * np.max(np.abs(x))


def place(track: np.ndarray, clip: np.ndarray, at: float, gain: float) -> None:
    i = int(at * SR)
    j = min(len(track), i + len(clip))
    if i < j:
        track[i:j] += clip[: j - i] * gain


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=75)
    args = ap.parse_args()
    total = args.seconds
    n = int(total * SR)
    L, R = np.zeros(n), np.zeros(n)

    chords = [[57, 60, 64], [53, 57, 60], [48, 55, 64], [55, 59, 62]]  # Am F C G (voiced low)
    arps = [[69, 72, 76, 79, 76, 72], [65, 69, 72, 76, 72, 69], [67, 72, 76, 79, 76, 74], [67, 71, 74, 79, 74, 71]]
    bar = 4 * BEAT
    t, k = 0.0, 0
    while t < total:
        c = k % 4
        p = pad(chords[c], bar + 1.6)
        place(L, p, t, 0.55); place(R, p, t, 0.5)
        bass = pad([chords[c][0] - 12], bar + 1.0)
        place(L, bass, t, 0.35); place(R, bass, t, 0.35)
        if k >= 1:  # arpeggio enters after the first bar
            for i, m in enumerate(arps[c]):
                at = t + i * (bar / 6)
                if rng.random() < 0.85:
                    s = pluck(m, 1.6)
                    pan = 0.35 + 0.3 * (i % 2)
                    place(L, s, at, 0.16 * (1 - pan) * 2); place(R, s, at, 0.16 * pan * 2)
        if k >= 2:  # soft groove from the third bar
            for b in range(4):
                if b in (0, 2):
                    place(L, kick(), t + b * BEAT, 0.32); place(R, kick(), t + b * BEAT, 0.32)
                for h in (0.5, 1.0):
                    sh = shaker()
                    place(L, sh, t + b * BEAT + h * BEAT - 0.5 * BEAT, 0.05); place(R, sh, t + b * BEAT + h * BEAT - 0.5 * BEAT, 0.07)
        t += bar
        k += 1

    L, R = reverb(L), reverb(R)
    fade = env(n, 1.5, 4.0)
    mix = np.stack([L * fade, R * fade], axis=1)
    mix *= 0.5 / (np.max(np.abs(mix)) + 1e-9)  # peak at -6 dBFS; the video lowers it further under speech

    out_wav = ROOT / "out" / "music.wav"
    out_wav.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(out_wav), "wb") as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes((mix * 32767).astype("<i2").tobytes())
    mp3 = ROOT / "public" / "music.mp3"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(out_wav), "-b:a", "160k", str(mp3)], check=True)
    print(mp3, round(mp3.stat().st_size / 1e6, 2), "MB")


if __name__ == "__main__":
    main()
