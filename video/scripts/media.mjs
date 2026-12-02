// Cut README media from the rendered video: one animated GIF per step, a poster, and a compressed MP4.
// Scene boundaries are computed the same way as src/timeline.ts. Run after `npm run render`:
//   node scripts/media.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "..", "docs", "media");
mkdirSync(out, { recursive: true });

const FPS = 30;
const MIN = { intro: 5.5, install: 8.5, claude: 8.5, open: 4.5, picker: 7, text: 6.5, speak: 7, script: 6.5, prompt: 6.5, outro: 6.5 };
const narration = JSON.parse(readFileSync(join(root, "src", "narration.json"), "utf8"));
const start = {};
let at = 0;
for (const [id, min] of Object.entries(MIN)) {
  start[id] = at;
  at += Math.ceil(Math.max(min, narration[id].seconds + 1.5) * FPS);
}
start.end = at;

const video = join(root, "out", "archi-tts-guide.mp4");
const clips = [
  ["install", "install", "claude"],
  ["ask-claude", "claude", "open"],
  ["voice-picker", "picker", "text"],
  ["try-voice", "text", "script"],
  ["script-prompt", "script", "outro"],
];
const ff = (...args) => execFileSync("ffmpeg", ["-y", "-loglevel", "error", ...args], { stdio: "inherit" });
const size = (p) => `${(statSync(p).size / 1e6).toFixed(2)} MB`;

for (const [name, from, to] of clips) {
  const ss = (start[from] + 8) / FPS, t = (start[to] - start[from] - 16) / FPS;
  const gif = join(out, `${name}.gif`);
  ff("-ss", ss.toFixed(2), "-t", t.toFixed(2), "-i", video, "-vf",
    "fps=10,scale=760:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=72:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
    gif);
  console.log(gif, size(gif));
}

const poster = join(out, "archi-tts-guide.jpg");
ff("-ss", ((start.intro + 120) / FPS).toFixed(2), "-i", video, "-frames:v", "1", "-vf", "scale=1280:-1", "-q:v", "3", poster);
console.log(poster, size(poster));

const mp4 = join(out, "archi-tts-guide.mp4");
ff("-i", video, "-c:v", "libx264", "-preset", "slow", "-crf", "27", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", mp4);
console.log(mp4, size(mp4));
