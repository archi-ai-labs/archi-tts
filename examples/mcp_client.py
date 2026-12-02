# /// script
# requires-python = ">=3.10"
# dependencies = ["mcp>=2.3"]
# ///
"""Call archi-tts from your own program over MCP (Streamable HTTP).

Needs an archi-tts HTTP server: `./install.sh --http` (LaunchAgent) or `archi-tts --http`.
Run:  uv run examples/mcp_client.py "Xin chào các bạn" --voice ngoc_huyen
"""

from __future__ import annotations

import argparse
import asyncio
import json

from mcp import Client


def payload(result) -> dict:
    """Every archi-tts tool returns one text block holding a JSON object."""
    return json.loads(result.content[0].text)


async def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("text")
    ap.add_argument("--voice", default=None, help="voice id from list_voices (default voice if omitted)")
    ap.add_argument("--url", default="http://127.0.0.1:8766/mcp")
    args = ap.parse_args()

    async with Client(args.url) as client:
        voices = payload(await client.call_tool("list_voices"))
        print("edition:", voices["edition"], "| voices:", ", ".join(v["id"] for v in voices["voices"]))

        # speak waits up to ~50 s; if another job is ahead in the queue it returns early with status "queued".
        job = payload(await client.call_tool("speak", {"text": args.text, "voice": args.voice}))
        while job.get("status") in ("queued", "running"):
            job = payload(await client.call_tool("job_status", {"job_id": job["job_id"], "wait_seconds": 30}))

        if job.get("status") != "done":
            raise SystemExit(f"archi-tts error: {job.get('error') or job}")
        r = job["result"]
        print(f"{r['duration_s']} s ->", r["wav"], r["mp3"], r["srt"], sep="\n  ")


if __name__ == "__main__":
    asyncio.run(main())
