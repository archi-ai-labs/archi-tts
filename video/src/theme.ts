// "Nhuộm chàm" tokens, the same values as src/archi_tts/web_static/index.html (dark mode) and brand/.
import { loadFont } from "@remotion/google-fonts/SpaceGrotesk";

export const { fontFamily } = loadFont("normal", { weights: ["400", "500", "600", "700"], subsets: ["latin", "vietnamese"] });

export const T = {
  bg: "#1d2b64",
  deep: "#172256",
  glow: "#2c3d86",
  panel: "#121a40",
  raised: "#1d2b64",
  hover: "#24346f",
  line: "#2f3f85",
  lineStrong: "#6d7fc4",
  field: "#0c1233",
  ink: "#f4f6fb",
  muted: "#8fa3e0",
  accent: "#e0a73a",
  onAccent: "#121a40",
  warn: "#f08a3c",
  ok: "#4ade80",
  font: `${fontFamily}, -apple-system, "Segoe UI", sans-serif`,
  mono: `ui-monospace, "SF Mono", Menlo, monospace`,
};

// Motion: enter with ease-out (cubic-bezier(.2,.8,.2,1)), never bounce; springs stay critically damped.
export const SPRING = { damping: 200, stiffness: 120, mass: 1 } as const;
export const SNAPPY = { damping: 26, stiffness: 260, mass: 0.8 } as const;
