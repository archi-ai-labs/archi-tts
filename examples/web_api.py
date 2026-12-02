"""Call archi-tts over the plain JSON API that the voice page uses (http://127.0.0.1:8770).

Standard library only. The page is served by whichever archi-tts server is running
(Claude Code / Claude Desktop, or `archi-tts --http`).
Run:  python3 examples/web_api.py "Xin chào các bạn" --voice ngoc_huyen --out hello.wav
"""

from __future__ import annotations

import argparse
import json
import time
import urllib.error
import urllib.request

BASE = "http://127.0.0.1:8770"


def call(path: str, body: dict | None = None) -> dict:
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:  # bad input comes back as 400 {"error": "..."}
        raise SystemExit(f"archi-tts error: {json.load(e).get('error', e)}") from None


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("text")
    ap.add_argument("--voice", default=None)
    ap.add_argument("--speed", type=float, default=1.0)
    ap.add_argument("--out", default="archi-tts.wav")
    args = ap.parse_args()

    voices = call("/api/voices")
    print("voices:", ", ".join(v["id"] for v in voices["voices"]))

    job = call("/api/speak", {"text": args.text, "voice": args.voice or voices["default_voice"], "speed": args.speed})
    while job["status"] in ("queued", "running"):
        time.sleep(0.8)
        job = call(f"/api/jobs/{job['job_id']}")
    if job["status"] != "done":
        raise SystemExit(f"archi-tts error: {job.get('error')}")

    urllib.request.urlretrieve(BASE + job["result"]["wav_url"], args.out)
    print(f"{job['result']['duration_s']} s -> {args.out}")


if __name__ == "__main__":
    main()
