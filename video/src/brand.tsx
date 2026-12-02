// The archi-tts icon, rasterised exactly like brand/build.py (24×24 cells in a 64-unit box, inset 5),
// so it can be assembled pixel by pixel on screen.
import React from "react";
import { interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import { SNAPPY } from "./theme";

const INDIGO = "#1d2b64", TURMERIC = "#e0a73a", PALE = "#8fa3e0";
const N = 24, INSET = 5, CELL = (64 - 2 * INSET) / N;

type Cell = { x: number; y: number; fill: string };

const rect = (x0: number, x1: number, y0: number, y1: number) => (u: number, v: number) => x0 <= u && u <= x1 && y0 <= v && v <= y1;
const bars = [rect(0.222, 0.333, 0.389, 0.611), rect(0.444, 0.556, 0.222, 0.778), rect(0.667, 0.778, 0.333, 0.667)];
const glyph = (u: number, v: number) => bars.some((b) => b(u, v));

export const ICON_CELLS: Cell[] = (() => {
  const c = (N - 1) / 2, half = N / 2, t = Math.max(1, Math.round(N / 18));
  const out: Cell[] = [];
  for (let y = 0; y < N; y++)
    for (let x = 0; x < N; x++) {
      const d = Math.abs(x - c) + Math.abs(y - c);
      let fill: string | null = null;
      if (half - t < d && d <= half) fill = Math.abs(x - c) <= t - 0.5 || Math.abs(y - c) <= t - 0.5 ? TURMERIC : PALE;
      if (glyph((x + 0.5) / N, (y + 0.5) / N) && d <= half - t) fill = TURMERIC;
      if (fill) out.push({ x, y, fill });
    }
  return out;
})();

/** The icon. `build` > 0 assembles it: cells drop in along the diagonal, the plate fades in first. */
export const PixelIcon: React.FC<{ size: number; build?: number; delay?: number }> = ({ size, build = 0, delay = 0 }) => {
  const frame = useCurrentFrame() - delay;
  const { fps } = useVideoConfig();
  const plate = build ? interpolate(frame, [0, 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) : 1;
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" shapeRendering="crispEdges">
      <rect x={1} y={1} width={62} height={62} rx={5} fill={INDIGO} opacity={plate} />
      {ICON_CELLS.map((cell, i) => {
        const p = build ? spring({ frame: frame - 6 - (cell.x + cell.y) * build, fps, config: SNAPPY }) : 1;
        return (
          <rect key={i} x={INSET + cell.x * CELL} y={INSET + cell.y * CELL - (1 - p) * 6} width={CELL + 0.02} height={CELL + 0.02}
            fill={cell.fill} opacity={p} />
        );
      })}
    </svg>
  );
};

/** The large corner mắt trám used as the page background (two stepped rings on a 40-cell grid). */
export const CornerMark: React.FC<{ color: string; opacity: number; size: number }> = ({ color, opacity, size }) => {
  let d = "";
  for (let y = 0; y < 40; y++)
    for (let x = 0; x < 40; x++) {
      const k = Math.abs(x - 19.5) + Math.abs(y - 19.5);
      if (k === 19 || k === 15) d += `M${x} ${y}h1v1h-1z`;
    }
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" shapeRendering="crispEdges" style={{ opacity }}>
      <path fill={color} d={d} />
    </svg>
  );
};
