// Shared pieces: easing helpers, icons, the on-screen cursor, subtitles, step rail and backdrop.
import React from "react";
import { AbsoluteFill, Easing, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import { CornerMark } from "./brand";
import { SPEECH, STEPS } from "./timeline";
import { SNAPPY, T } from "./theme";

export const ease = Easing.bezier(0.2, 0.8, 0.2, 1);
export const easeInOut = Easing.bezier(0.45, 0, 0.25, 1);

/** 0→1 between two frames with the enter curve. */
export const prog = (frame: number, from: number, to: number, curve = ease) =>
  interpolate(frame, [from, to], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: curve });

/** Text typed at `cps` characters per second from `start`. */
export const typed = (text: string, frame: number, start: number, cps = 22, fps = 30) => {
  const n = Math.max(0, Math.floor(((frame - start) / fps) * cps));
  return [...text].slice(0, n).join("");
};

/** Position along keyframes [frame, x, y], eased between each pair. */
export const along = (frame: number, keys: [number, number, number][]) => {
  if (frame <= keys[0][0]) return { x: keys[0][1], y: keys[0][2] };
  for (let i = 1; i < keys.length; i++) {
    const [f1, x1, y1] = keys[i], [f0, x0, y0] = keys[i - 1];
    if (frame <= f1) {
      const p = interpolate(frame, [f0, f1], [0, 1], { easing: easeInOut });
      return { x: x0 + (x1 - x0) * p, y: y0 + (y1 - y0) * p };
    }
  }
  const last = keys[keys.length - 1];
  return { x: last[1], y: last[2] };
};

const PATHS: Record<string, string> = {
  play: "M8 5v14l11-7z",
  pause: "M8 5h3v14H8zM13 5h3v14h-3z",
  speaker: "M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7",
  stop: "M6 15v-4M10 18V7M14 16V9M18 14v-2",
  copy: "M9 9h11v11H9zM5 15V5a2 2 0 0 1 2-2h8",
  check: "M5 12.5 10 17l9-10",
  clock: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
  download: "M12 4v11M7 10l5 5 5-5M5 20h14",
  plus: "M12 5v14M5 12h14",
  eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  chevron: "m6 9 6 6 6-6",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-3.5-3.5",
  list: "M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01",
  chat: "M4 5h16v11H9l-5 4z",
  history: "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 8v4l3 2",
  terminal: "M4 6l5 6-5 6M12 18h8",
  file: "M6 3h8l4 4v14H6zM14 3v4h4",
  link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
};

export const Icon: React.FC<{ name: keyof typeof PATHS | string; size?: number; color?: string; fill?: boolean; stroke?: number }> = ({
  name, size = 18, color = "currentColor", fill = false, stroke = 2,
}) => (
  <svg width={size} height={size} viewBox="0 0 24 24" style={{ flex: "none", display: "block" }}
    fill={fill ? color : "none"} stroke={fill ? "none" : color} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round">
    <path d={PATHS[name]} />
  </svg>
);

/** Mouse pointer with a press dip and a ring at each click. Coordinates are in the parent's space. */
export const Cursor: React.FC<{ x: number; y: number; clicks?: number[]; show?: number }> = ({ x, y, clicks = [], show = 1 }) => {
  const frame = useCurrentFrame();
  const press = clicks.reduce((s, c) => Math.max(s, interpolate(frame - c, [-3, 0, 5], [0, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" })), 0);
  return (
    <>
      {clicks.map((c) => {
        const p = prog(frame, c, c + 18);
        if (frame < c || p >= 1) return null;
        return (
          <div key={c} style={{ position: "absolute", left: x - 24, top: y - 24, width: 48, height: 48, borderRadius: "50%",
            border: `3px solid ${T.accent}`, opacity: (1 - p) * 0.9 * show, transform: `scale(${0.4 + p * 1.2})` }} />
        );
      })}
      <svg width={34} height={34} viewBox="0 0 24 24" style={{ position: "absolute", left: x - 6, top: y - 3, opacity: show,
        transform: `scale(${1 - press * 0.14})`, transformOrigin: "6px 3px", filter: "drop-shadow(0 4px 8px rgb(0 0 0 / .45))" }}>
        <path d="M5 2.5v17.2l4.6-4.4 3 6.6 2.9-1.3-3-6.5h6.4z" fill="#ffffff" stroke="#121a40" strokeWidth={1.4} strokeLinejoin="round" />
      </svg>
    </>
  );
};

/** Background: indigo gradient, lighter in the bottom-right corner where the large mắt trám sits. */
export const Backdrop: React.FC = () => {
  const frame = useCurrentFrame();
  const drift = Math.sin((frame / 30) * (Math.PI / 12)) * 10;
  return (
    <AbsoluteFill style={{
      background: `radial-gradient(120% 90% at 100% 100%, ${T.glow} 0%, transparent 60%), linear-gradient(135deg, ${T.deep} 0%, ${T.bg} 55%)`,
    }}>
      <div style={{ position: "absolute", right: -120, bottom: -160 + drift,
        WebkitMaskImage: "linear-gradient(315deg, #000 30%, transparent 85%)" }}>
        <CornerMark color={T.muted} opacity={0.14} size={820} />
      </div>
    </AbsoluteFill>
  );
};

/** Subtitles: the line being spoken, words lighting up as the narrator reaches them. */
export const Captions: React.FC = () => {
  const frame = useCurrentFrame();
  const line = SPEECH.find((s) => frame >= s.from - 6 && frame <= s.to + 14);
  if (!line) return null;
  const inP = prog(frame, line.from - 6, line.from + 4), outP = prog(frame, line.to + 4, line.to + 14);
  const words = line.text.split(" ");
  const total = line.text.length;
  let seen = 0;
  const reached = ((frame - line.from) / (line.to - line.from)) * total;
  return (
    <div style={{ position: "absolute", left: 0, right: 0, bottom: 44, display: "flex", justifyContent: "center",
      opacity: inP * (1 - outP), transform: `translateY(${(1 - inP) * 12}px)` }}>
      <div style={{ maxWidth: 1360, background: "rgb(12 18 51 / .88)", border: `1px solid ${T.line}`, borderRadius: 18,
        padding: "14px 28px", fontFamily: T.font, fontSize: 34, lineHeight: 1.35, fontWeight: 500, textAlign: "center" }}>
        {words.map((w, i) => {
          const lit = seen <= reached;
          seen += w.length + 1;
          return <span key={i} style={{ color: lit ? T.ink : "#5f6fa8" }}>{w}{i < words.length - 1 ? " " : ""}</span>;
        })}
      </div>
    </div>
  );
};

/**
 * Top-left chapter card. A turmeric tile holds the step number, the step name sits beside it, and under the name
 * one track split into three equal segments: done segments are pale, the current one fills with turmeric as the
 * chapter plays, and a small mắt trám diamond marks each boundary. On a step change the number and name roll up.
 */
export const StepRail: React.FC = () => {
  const frame = useCurrentFrame();
  const first = STEPS[0].from, last = STEPS[STEPS.length - 1].to;
  if (frame < first - 12 || frame > last + 12) return null;
  const vis = prog(frame, first - 12, first + 8) * (1 - prog(frame, last - 8, last + 12));
  const idx = Math.max(0, STEPS.findIndex((s) => frame < s.to));
  const roll = (i: number) => {
    // 0 → 1 while step i rolls in; 1 → 2 while it rolls out to the next one.
    const s = STEPS[i];
    return prog(frame, s.from - 2, s.from + 12) + (i < STEPS.length - 1 ? prog(frame, s.to - 2, s.to + 12) : 0);
  };
  const Roller: React.FC<{ render: (i: number) => React.ReactNode; height: number; width: number }> = ({ render, height, width }) => (
    <div style={{ position: "relative", width, height, overflow: "hidden" }}>
      {STEPS.map((_, i) => {
        const r = roll(i);
        if (r <= 0 || r >= 2) return null;
        const y = r <= 1 ? (1 - r) * height : -(r - 1) * height;
        return <div key={i} style={{ position: "absolute", left: 0, top: 0, whiteSpace: "nowrap", transform: `translateY(${y}px)` }}>{render(i)}</div>;
      })}
    </div>
  );
  const SEG = 128, GAP = 14;
  return (
    <div style={{ position: "absolute", left: 40, top: 30, display: "flex", alignItems: "center", gap: 18, fontFamily: T.font,
      opacity: vis, transform: `translateY(${(1 - vis) * -10}px)`,
      background: "rgb(12 18 51 / .92)", border: `1px solid ${T.line}`, borderRadius: 16, padding: "12px 22px 12px 12px",
      boxShadow: "0 16px 36px rgb(0 0 0 / .38), inset 0 1px 0 rgb(255 255 255 / .04)" }}>
      <div style={{ position: "relative", width: 64, height: 64, borderRadius: 12, background: T.accent, color: T.onAccent,
        display: "grid", placeItems: "center", boxShadow: "inset 0 -3px 0 rgb(0 0 0 / .14)" }}>
        <Roller height={44} width={64} render={(i) => <div style={{ width: 64, textAlign: "center", fontSize: 38, fontWeight: 700,
          lineHeight: "44px", fontVariantNumeric: "tabular-nums" }}>{i + 1}<span style={{ fontSize: 15, opacity: 0.55, marginLeft: 1 }}>/{STEPS.length}</span></div>} />
      </div>
      <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <Roller height={36} width={SEG * STEPS.length + GAP * (STEPS.length - 1)} render={(i) =>
          <div style={{ fontSize: 28, fontWeight: 600, lineHeight: "36px", color: T.ink }}>{STEPS[i].label}</div>} />
        <div style={{ position: "relative", display: "flex", alignItems: "center", gap: GAP, height: 12 }}>
          {STEPS.map((s, i) => {
            const fill = prog(frame, s.from, s.to, (t) => t);
            const done = frame >= s.to, active = i === idx && !done;
            return (
              <React.Fragment key={s.label}>
                <div style={{ position: "relative", width: SEG, height: 6, borderRadius: 3, background: T.line, overflow: "hidden" }}>
                  <div style={{ position: "absolute", inset: 0, width: `${fill * 100}%`, borderRadius: 3,
                    background: done ? T.muted : T.accent, boxShadow: active ? `0 0 10px ${T.accent}` : "none" }} />
                </div>
                {i < STEPS.length - 1 && (
                  <span style={{ position: "absolute", left: (i + 1) * SEG + i * GAP + GAP / 2 - 5, width: 10, height: 10,
                    transform: "rotate(45deg)", borderRadius: 1.5,
                    background: done ? T.muted : "transparent", border: done ? "none" : `1.5px solid ${T.line}` }} />
                )}
              </React.Fragment>
            );
          })}
        </div>
      </div>
    </div>
  );
};

/** Fades and lifts a scene in, fades it out at the end. */
export const Shell: React.FC<{ frames: number; children: React.ReactNode }> = ({ frames, children }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = spring({ frame, fps, config: SNAPPY });
  const exit = prog(frame, frames - 10, frames);
  return (
    <AbsoluteFill style={{ opacity: Math.min(1, enter * 1.2) * (1 - exit), transform: `translateY(${(1 - enter) * 30 - exit * 16}px)` }}>
      {children}
    </AbsoluteFill>
  );
};
