// README banner (docs/media/banner.png): the icon and name on the left, the 15 built-in voices as a choir on the right.
// Rendered as a still at 2× by scripts/media.mjs. A PNG rather than an SVG because GitHub shows SVGs as images,
// where Space Grotesk and the Vietnamese diacritics would fall back to a system font.
import React from "react";
import { AbsoluteFill } from "remotion";
import { avatar } from "./avatar";
import { CornerMark, PixelIcon } from "./brand";
import { T } from "./theme";
import voices from "./voices.json";

const BUILT_IN = (voices as { id: string; gender: string; engine: string }[]).filter((v) => v.engine === "vieneu");
const SPEAKER = "ngoc_huyen"; // the narrator of the guide video
const SIZE = 70, GAP = 14, PER_ROW = 5;

const Face: React.FC<{ v: (typeof BUILT_IN)[number] }> = ({ v }) => {
  const on = v.id === SPEAKER;
  return (
    <div style={{ position: "relative", width: SIZE, height: SIZE }}>
      <div style={{ width: SIZE, height: SIZE, borderRadius: "50%", overflow: "hidden",
        boxShadow: on ? `0 0 0 4px ${T.accent}, 0 10px 24px rgb(0 0 0 / .35)` : `0 0 0 1.5px ${T.line}, 0 8px 18px rgb(0 0 0 / .25)` }}
        dangerouslySetInnerHTML={{ __html: avatar(v).replace("<svg ", '<svg width="100%" height="100%" ') }} />
      {on && (
        <div style={{ position: "absolute", right: -16, bottom: -6, height: 26, padding: "0 8px", borderRadius: 13, background: T.accent,
          display: "flex", alignItems: "center", gap: 3, boxShadow: "0 4px 10px rgb(0 0 0 / .3)" }}>
          {[8, 15, 11, 17, 9].map((h, i) => <span key={i} style={{ width: 3, height: h, borderRadius: 2, background: T.onAccent }} />)}
        </div>
      )}
    </div>
  );
};

export const Banner: React.FC = () => (
  <AbsoluteFill style={{ fontFamily: T.font, color: T.ink, overflow: "hidden",
    background: `radial-gradient(90% 120% at 100% 100%, ${T.glow} 0%, transparent 62%), linear-gradient(135deg, ${T.deep} 0%, ${T.bg} 60%)` }}>
    <div style={{ position: "absolute", right: -150, bottom: -260, WebkitMaskImage: "linear-gradient(315deg, #000 30%, transparent 80%)" }}>
      <CornerMark color={T.muted} opacity={0.16} size={720} />
    </div>

    <div style={{ position: "absolute", left: 68, top: 0, bottom: 0, display: "flex", alignItems: "center", gap: 32 }}>
      <PixelIcon size={160} />
      <div>
        <div style={{ fontSize: 104, fontWeight: 700, letterSpacing: -2.5, lineHeight: 1 }}>archi-tts</div>
        <div style={{ marginTop: 18, fontSize: 34, lineHeight: 1.3, color: T.ink, fontWeight: 500 }}>
          Lồng tiếng tiếng Việt,<br />chạy ngay trên máy Mac
        </div>
        <div style={{ marginTop: 16, fontSize: 21, color: T.muted }}>Archi AI Labs</div>
      </div>
    </div>

    <div style={{ position: "absolute", right: 72, top: 0, bottom: 0, display: "flex", flexDirection: "column", justifyContent: "center", gap: GAP - 4 }}>
      {[0, 1, 2].map((row) => (
        <div key={row} style={{ display: "flex", gap: GAP, marginLeft: row === 1 ? 0 : (SIZE + GAP) / 2, marginRight: row === 1 ? (SIZE + GAP) / 2 : 0 }}>
          {BUILT_IN.slice(row * PER_ROW, row * PER_ROW + PER_ROW).map((v) => <Face key={v.id} v={v} />)}
        </div>
      ))}
    </div>
  </AbsoluteFill>
);
