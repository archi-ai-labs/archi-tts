"""Generate the voice-over with archi-tts itself, one file per scene.

Uses the web API of a running archi-tts server (the MCP server serves it on http://127.0.0.1:8770).
Writes public/narration/<scene>.wav and src/narration.json (text + duration per scene), which the video
reads to size each scene. Run: python3 scripts/narration.py [--voice ngoc_huyen] [--force]
"""

from __future__ import annotations

import argparse
import json
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "public" / "narration"
META = ROOT / "src" / "narration.json"

# Scene id -> (subtitle as written, what the narrator is fed). English names are respelled the way a
# Vietnamese speaker says them, so the engine does not spell them letter by letter.
LINES: dict[str, tuple[str, str]] = {
    "intro": ("Đây là archi-tts: lồng tiếng tiếng Việt, chạy ngay trên máy Mac của bạn.",
              "Đây là a-chi ti ti ét: lồng tiếng tiếng Việt, chạy ngay trên máy Mác của bạn."),
    "install": ("Bước một: nói với Claude Code, cài plugin archi-tts. Mở phiên mới là dùng được, có sẵn 15 giọng đọc.",
                "Bước một: nói với Claude Code, cài pờ-lắc-in a-chi ti ti ét. Mở phiên mới là dùng được, có sẵn mười lăm giọng đọc."),
    "claude": ("Bước hai: nhờ Claude lồng tiếng. Đưa câu cần đọc, chọn giọng, Claude trả về file MP3 kèm phụ đề.",
               "Bước hai: nhờ Claude lồng tiếng. Đưa câu cần đọc, chọn giọng, Claude trả về file em pê ba kèm phụ đề."),
    "open": ("Muốn nghe thử trước, hãy mở trang Thử giọng đọc ngay trên trình duyệt.",
             "Muốn nghe thử trước, hãy mở trang Thử giọng đọc ngay trên trình duyệt."),
    "picker": ("Bấm vào tên giọng để mở menu. Gõ để tìm, bấm loa để nghe mẫu.",
               "Bấm vào tên giọng để mở menu. Gõ để tìm, bấm loa để nghe mẫu."),
    "text": ("Gõ câu cần đọc, rồi chỉnh tốc độ, cao độ và âm lượng.",
             "Gõ câu cần đọc, rồi chỉnh tốc độ, cao độ và âm lượng."),
    "speak": ("Bấm Đọc thử. Vài giây sau đã có bản nghe, kèm sóng âm để tua.",
              "Bấm Đọc thử. Vài giây sau đã có bản nghe, kèm sóng âm để tua."),
    "script": ("Bấm dấu cộng để gom nhiều câu, nhiều giọng thành một kịch bản.",
               "Bấm dấu cộng để gom nhiều câu, nhiều giọng thành một kịch bản."),
    "prompt": ("Ưng rồi thì chép prompt, dán vào Claude để lồng tiếng cả video.",
               "Ưng rồi thì chép pờ-rom, dán vào Claude để lồng tiếng cả video."),
    "outro": ("archi-tts, của Archi AI Labs. Cài ngay để thử nhé!",
              "A-chi ti ti ét, của A-chi Ây Ai Láp. Cài ngay để thử nhé!"),
}


def call(base: str, path: str, body: dict | None = None) -> dict:
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(base + path, data=data, headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.load(r)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8770")
    ap.add_argument("--voice", default="ngoc_huyen")
    ap.add_argument("--speed", type=float, default=1.0)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    OUT.mkdir(parents=True, exist_ok=True)
    old = json.loads(META.read_text("utf-8")) if META.exists() else {}
    meta: dict[str, dict] = {}
    for scene, (text, spoken) in LINES.items():
        wav = OUT / f"{scene}.wav"
        prev = old.get(scene)
        if not args.force and wav.exists() and prev and prev.get("spoken") == spoken and prev.get("voice") == args.voice:
            meta[scene] = prev
            print(f"{scene}: kept ({prev['seconds']:.2f}s)")
            continue
        job = call(args.base, "/api/speak", {"text": spoken, "voice": args.voice, "emotion": "trung_tinh",
                                             "speed": args.speed, "pitch": 0, "volume": 0})
        while job["status"] not in ("done", "error"):
            time.sleep(0.8)
            job = call(args.base, f"/api/jobs/{job['job_id']}")
        if job["status"] == "error":
            raise SystemExit(f"{scene}: {job['error']}")
        res = job["result"]
        urllib.request.urlretrieve(args.base + res["wav_url"], wav)
        meta[scene] = {"text": text, "spoken": spoken, "voice": args.voice, "seconds": round(res["duration_s"], 3),
                       "file": f"narration/{scene}.wav"}
        print(f"{scene}: {res['duration_s']:.2f}s")
    META.write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", "utf-8")
    print("total", round(sum(m["seconds"] for m in meta.values()), 1), "s")


if __name__ == "__main__":
    main()
