// Scene order and length. Each scene lasts at least as long as its action needs and always long enough
// for its narration (from scripts/narration.py) plus a short lead-in and tail.
import narration from "./narration.json";

export const FPS = 30;
export const LEAD = 12; // frames between a scene starting and its narration starting

export type SceneId = keyof typeof narration;

const MIN_SECONDS: Record<SceneId, number> = {
  intro: 5.5, install: 8.5, claude: 8.5, open: 4.5, picker: 7, text: 6.5, speak: 7, script: 6.5, prompt: 6.5, outro: 6.5,
};

export const SCENES = (Object.keys(MIN_SECONDS) as SceneId[]).map((id) => {
  const n = narration[id];
  return {
    id,
    text: n.text,
    file: n.file,
    seconds: n.seconds,
    frames: Math.ceil(Math.max(MIN_SECONDS[id], n.seconds + 1.5) * FPS),
  };
});

export const START = {} as Record<SceneId, number>;
export const LENGTH = {} as Record<SceneId, number>;
let at = 0;
for (const s of SCENES) {
  START[s.id] = at;
  LENGTH[s.id] = s.frames;
  at += s.frames;
}
export const TOTAL = at;

// Narration windows in absolute frames, used for subtitles and to lower the music under speech.
export const SPEECH = SCENES.map((s) => ({
  id: s.id,
  text: s.text,
  from: START[s.id] + LEAD,
  to: START[s.id] + LEAD + Math.round(s.seconds * FPS),
}));

// Chapters shown in the step rail.
export const STEPS = [
  { label: "Cài đặt", from: START.install, to: START.claude },
  { label: "Nhờ Claude đọc", from: START.claude, to: START.open },
  { label: "Trang thử giọng", from: START.open, to: START.outro },
];
