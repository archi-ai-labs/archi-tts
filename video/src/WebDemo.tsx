// The "Thử giọng đọc" page, rebuilt at its real size and driven frame by frame: a cursor clicks through
// the voice menu, the text box, Đọc thử, the script and the Claude prompt, while the camera follows.
// Layout numbers mirror src/archi_tts/web_static/index.html (one 760 px column, dark mode).
import React from "react";
import { AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import { avatar } from "./avatar";
import { PixelIcon } from "./brand";
import { Cursor, Icon, along, ease, easeInOut, prog, typed } from "./kit";
import { START } from "./timeline";
import { SNAPPY, SPRING, T } from "./theme";
import VOICES from "./voices.json";

// Scene offsets inside this sequence.
const O = 0;
const P = START.picker - START.open;
const X = START.text - START.open;
const S = START.speak - START.open;
const K = START.script - START.open;
const R = START.prompt - START.open;
export const WEB_FRAMES = START.outro - START.open;

// Browser window on the stage, content origin below its toolbar.
const WIN = { x: 320, y: 150, w: 1280, h: 780, bar: 44 };
const COL = 260;

type V = (typeof VOICES)[number];
const voice = (id: string) => VOICES.find((v) => v.id === id) as V;
const meta = (v: V) => (v.engine === "omnivoice" ? "Giọng clone, 4 cảm xúc" : `${v.gender === "nữ" ? "Nữ" : "Nam"}, ${v.style}`);

const Av: React.FC<{ id: string; size: number }> = ({ id, size }) => (
  <span style={{ width: size, height: size, borderRadius: "50%", overflow: "hidden", display: "block", flex: "none",
    boxShadow: `0 0 0 1px ${T.line}` }} dangerouslySetInnerHTML={{ __html: avatar(voice(id)).replace("<svg ", '<svg width="100%" height="100%" ') }} />
);

const abs = (x: number, y: number, w?: number, h?: number): React.CSSProperties => ({ position: "absolute", left: x, top: y, width: w, height: h });

const Seg: React.FC<{ x: number; y: number; w: number; items: string[]; on: number; slide?: number }> = ({ x, y, w, items, on, slide }) => {
  const cw = (w - 6) / items.length;
  const pos = slide ?? on;
  return (
    <div style={{ ...abs(x, y, w, 36), background: T.raised, borderRadius: 9 }}>
      <div style={{ ...abs(3 + pos * cw, 3, cw, 30), background: T.panel, borderRadius: 7, boxShadow: `0 0 0 1px ${T.lineStrong}` }} />
      {items.map((it, i) => (
        <div key={it} style={{ ...abs(3 + i * cw, 3, cw, 30), display: "grid", placeItems: "center", fontSize: 13,
          color: i === on ? T.ink : T.muted, fontWeight: i === on ? 600 : 400 }}>{it}</div>
      ))}
    </div>
  );
};

const Btn: React.FC<{ x: number; y: number; w: number; h?: number; primary?: boolean; pressed?: number; children: React.ReactNode }> = ({
  x, y, w, h = 40, primary, pressed = 0, children,
}) => (
  <div style={{ ...abs(x, y, w, h), borderRadius: 8, display: "flex", alignItems: "center", justifyContent: "center", gap: 8,
    background: primary ? T.accent : "transparent", color: primary ? T.onAccent : T.muted, fontWeight: primary ? 600 : 400,
    border: primary ? "none" : `1px solid transparent`, fontSize: 14, transform: `scale(${1 - pressed * 0.05})` }}>{children}</div>
);

const pressAt = (f: number, at: number) => interpolate(f - at, [-2, 0, 6], [0, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });

const Wave: React.FC<{ n: number; grow: number; played: number; seed: number }> = ({ n, grow, played, seed }) => (
  <div style={{ display: "flex", alignItems: "center", gap: 2, height: 26, flex: 1 }}>
    {Array.from({ length: n }, (_, i) => {
      const h = 0.15 + 0.85 * Math.abs(Math.sin(i * 0.9 + seed) * Math.sin(i * 0.23 + seed * 3));
      const g = interpolate(grow * n - i, [0, 6], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
      return <span key={i} style={{ flex: 1, minWidth: 1, height: `${(12 + 88 * h) * g}%`, borderRadius: 1, background: i / n < played ? T.accent : T.lineStrong }} />;
    })}
  </div>
);

export const WebDemo: React.FC = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();

  // ---------- state over time
  const pageIn = spring({ frame: f - 30, fps, config: SPRING });
  const winIn = spring({ frame: f, fps, config: SPRING });
  const url = typed("127.0.0.1:8770", f, 6, 24);

  const pickerOpen = f >= P + 30 && f < P + 112;
  const popIn = spring({ frame: f - (P + 30), fps, config: SNAPPY });
  const search = f >= P + 46 ? typed("kể", f, P + 46, 6) : "";
  const sampling = f >= P + 80 && f < P + 104;
  const chosen = f >= P + 108 ? "ngoc_linh" : "ngoc_huyen";

  const oldText = "Xin chào, hôm nay chúng ta tìm hiểu chip AI mới. Nó nhanh gấp đôi thế hệ trước, giá khoảng 25 triệu đồng!";
  const newText = "Chào mừng các bạn quay lại kênh, hôm nay mình review điện thoại mới!";
  const text = f < X + 14 ? oldText : typed(newText, f, X + 16, 32);
  const focusedText = f >= X + 10 && f < X + 96;
  const fast = f >= X + 112;
  const speedSlide = interpolate(f, [X + 112, X + 122], [1, 2], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: ease });

  const sent = f >= S + 18;
  const take = spring({ frame: f - (S + 22), fps, config: SPRING });
  const takeState = f < S + 48 ? "wait" : f < S + 82 ? "run" : "ok";
  const grow = prog(f, S + 82, S + 100);
  const played = prog(f, S + 90, S + 90 + 72, (t) => t);
  const playing = played > 0 && played < 1;

  const added = f >= K + 16;
  const scroll = interpolate(f, [K + 22, K + 40, R + 4, R + 22], [0, 160, 160, 250], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: easeInOut });
  const tab = f >= R + 14 ? 2 : f >= K + 44 ? 1 : 0;
  const line2 = typed("[pham_tuyen] Còn đây là phần đánh giá chi tiết.", f, K + 58, 34);
  const scriptRun = f >= K + 150;
  const promptReveal = prog(f, R + 20, R + 64, (t) => t);
  const copied = f >= R + 84;

  // ---------- cursor path (page coordinates; the cursor scrolls with the page)
  const cur = along(f, [
    [P + 0, 900, 620], [P + 24, 372, 128], [P + 62, 560, 260], [P + 76, 675, 299], [P + 96, 675, 299], [P + 104, 430, 299],
    [X + 0, 520, 330], [X + 10, 640, 236], [X + 96, 900, 300], [X + 110, 472, 350],
    [S + 0, 600, 420], [S + 16, 926, 459], [S + 60, 960, 520],
    [K + 0, 940, 560], [K + 14, 930, 610], [K + 30, 700, 570], [K + 44, 473, 540], [K + 110, 520, 700], [K + 148, 371, 806],
    [R + 0, 520, 600], [R + 14, 627, 540], [R + 66, 560, 860], [R + 84, 371, 942],
  ]);
  const clicks = [P + 28, P + 78, P + 104, X + 10, X + 110, S + 16, K + 14, K + 44, K + 148, R + 14, R + 84];
  const cursorShow = prog(f, P - 4, P + 6);

  // ---------- camera: focus point (page coords) and zoom
  const camKeys: [number, number, number, number][] = [
    [O, 470, -22, 1.8], [O + 34, 470, -22, 1.8], [O + 64, 640, 368, 1], [P + 26, 640, 368, 1], [P + 44, 494, 330, 1.5], [P + 112, 494, 330, 1.5], [P + 130, 600, 260, 1.25],
    [X + 0, 600, 260, 1.25], [X + 12, 640, 290, 1.4], [X + 100, 640, 300, 1.35],
    [S + 0, 700, 420, 1.3], [S + 26, 640, 560, 1.3], [S + 120, 640, 560, 1.3],
    [K + 20, 640, 640, 1.25], [K + 140, 640, 700, 1.25], [R + 10, 640, 760, 1.25], [R + 90, 640, 830, 1.25],
  ];
  let cam = camKeys[0];
  for (let i = 1; i < camKeys.length; i++) {
    const [f0, ...a] = camKeys[i - 1], [f1, ...b] = camKeys[i];
    if (f >= f0) {
      const p = interpolate(f, [f0, f1], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: easeInOut });
      cam = [f, a[0] + (b[0] - a[0]) * p, a[1] + (b[1] - a[1]) * p, a[2] + (b[2] - a[2]) * p];
    }
  }
  const [, fx, fy, s] = cam;
  const stageX = WIN.x + fx, stageY = WIN.y + WIN.bar + fy - scroll;
  const camera = `translate(${960 - stageX * s}px, ${500 - stageY * s}px) scale(${s})`;

  // ---------- voice list in the popover
  const q = search.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const match = (v: V) => !q || `${v.name} ${meta(v)}`.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase().includes(q);
  const groups: [string, V[]][] = [
    ["Giọng clone, đổi được cảm xúc", VOICES.filter((v) => v.engine === "omnivoice" && match(v))],
    ["Nữ", VOICES.filter((v) => v.engine !== "omnivoice" && v.gender === "nữ" && match(v))],
    ["Nam", VOICES.filter((v) => v.engine !== "omnivoice" && v.gender !== "nữ" && match(v))],
  ];
  let ly = 0;
  const rows: React.ReactNode[] = [];
  for (const [title, list] of groups) {
    if (!list.length) continue;
    rows.push(<div key={title} style={{ ...abs(8, ly + 8), fontSize: 12, fontWeight: 600, color: T.muted }}>{title}</div>);
    ly += 28;
    for (const v of list) {
      const on = v.id === chosen, hot = v.id === "ngoc_linh" && f >= P + 100;
      rows.push(
        <div key={v.id} style={{ ...abs(0, ly, 396, 44), borderRadius: 10, background: on || hot ? T.raised : "transparent", display: "flex", alignItems: "center", gap: 10, padding: "0 8px" }}>
          <Av id={v.id} size={32} />
          <div style={{ display: "flex", flexDirection: "column", flex: 1 }}>
            <span style={{ fontSize: 14, fontWeight: on ? 600 : 400 }}>{v.name}</span>
            <span style={{ fontSize: 12, color: T.muted }}>{meta(v)}</span>
          </div>
          <span style={{ position: "relative", width: 34, height: 34, display: "grid", placeItems: "center", color: T.muted }}>
            {v.id === "ngoc_linh" && sampling && [0, 8, 16].map((d) => {
              const p = ((f - (P + 80) - d) % 24) / 24;
              return p >= 0 ? <span key={d} style={{ position: "absolute", inset: 4, borderRadius: "50%", border: `2px solid ${T.accent}`, opacity: 1 - p, transform: `scale(${1 + p * 0.9})` }} /> : null;
            })}
            <Icon name={v.id === "ngoc_linh" && sampling ? "stop" : "speaker"} size={16} color={v.id === "ngoc_linh" && sampling ? T.accent : T.muted} />
          </span>
        </div>,
      );
      ly += 46;
    }
  }

  const cv = voice(chosen);
  const speedVal = fast ? "1,15×" : "1×";

  return (
    <AbsoluteFill style={{ fontFamily: T.font, color: T.ink }}>
      <div style={{ position: "absolute", left: 0, top: 0, transformOrigin: "0 0", transform: camera }}>
        {/* browser window */}
        <div style={{ ...abs(WIN.x, WIN.y + (1 - winIn) * 40, WIN.w, WIN.h), opacity: winIn, borderRadius: 16, overflow: "hidden",
          border: `1px solid ${T.line}`, boxShadow: "0 40px 100px rgb(0 0 0 / .5)", background: T.bg }}>
          <div style={{ ...abs(0, 0, WIN.w, WIN.bar), background: "#0f1638", display: "flex", alignItems: "center", gap: 10, padding: "0 16px" }}>
            {["#f87171", "#f0a73a", "#4ade80"].map((c) => <span key={c} style={{ width: 12, height: 12, borderRadius: "50%", background: c, opacity: 0.8 }} />)}
            <div style={{ marginLeft: 20, height: 28, flex: 1, maxWidth: 560, borderRadius: 8, background: T.panel, display: "flex", alignItems: "center", gap: 8,
              padding: "0 12px", fontSize: 14, color: T.muted }}>
              <Icon name="search" size={14} /> {url}<span style={{ opacity: url.length < 14 && Math.floor(f / 12) % 2 === 0 ? 1 : 0 }}>|</span>
            </div>
          </div>
          {/* page */}
          <div style={{ ...abs(0, WIN.bar, WIN.w, WIN.h - WIN.bar), overflow: "hidden", opacity: pageIn,
            background: `radial-gradient(120% 90% at 100% 100%, ${T.glow} 0%, transparent 60%), linear-gradient(135deg, ${T.deep} 0%, ${T.bg} 55%)` }}>
            <div style={{ ...abs(0, -scroll + (1 - pageIn) * 16, WIN.w, 1200) }}>
              {/* header */}
              <div style={{ ...abs(0, 0, WIN.w, 60), borderBottom: `1px solid ${T.line}`, display: "flex", alignItems: "center", gap: 12, padding: "0 24px" }}>
                <PixelIcon size={32} />
                <div style={{ display: "flex", flexDirection: "column", lineHeight: 1.15 }}>
                  <b style={{ fontSize: 15 }}>archi-tts</b><span style={{ fontSize: 11, color: T.muted }}>Archi AI Labs</span>
                </div>
                <span style={{ width: 1, height: 24, background: T.line }} />
                <span style={{ fontSize: 16, fontWeight: 600 }}>Thử giọng đọc</span>
                <span style={{ fontSize: 12, color: T.muted, border: `1px solid ${T.line}`, borderRadius: 999, padding: "0 8px" }}>bản full</span>
              </div>

              {/* the script page */}
              <div style={{ ...abs(COL, 84, 760, 414), background: T.panel, borderRadius: 14 }} />
              <div style={{ ...abs(284, 104, 184, 44), borderRadius: 999, background: f >= P + 20 && f < P + 34 ? T.hover : "transparent",
                display: "flex", alignItems: "center", gap: 10, padding: "4px 10px 4px 4px" }}>
                <Av id={chosen} size={36} />
                <div style={{ display: "flex", flexDirection: "column" }}>
                  <b style={{ fontSize: 16 }}>{cv.name}</b><span style={{ fontSize: 12, color: T.muted }}>{meta(cv)}</span>
                </div>
                <span style={{ transform: `rotate(${pickerOpen ? 180 : 0}deg)`, color: T.ink }}><Icon name="chevron" size={16} /></span>
              </div>
              <div style={{ ...abs(474, 109, 34, 34), display: "grid", placeItems: "center", color: T.ink }}><Icon name="speaker" size={16} /></div>

              <div style={{ ...abs(284, 162), fontSize: 13, fontWeight: 600 }}>Câu cần đọc</div>
              <div style={{ ...abs(284, 186, 712, 104), borderRadius: 10, background: T.field, border: `1px solid ${focusedText ? "transparent" : T.lineStrong}`,
                outline: focusedText ? `2px solid ${T.accent}` : "none", outlineOffset: 1, padding: "12px 14px", fontSize: 19, lineHeight: 1.6 }}>
                {text}{focusedText && Math.floor(f / 15) % 2 === 0 ? <span style={{ color: T.accent }}>|</span> : null}
              </div>

              {[["Tốc độ", speedVal, ["Chậm", "Vừa", "Nhanh"], fast ? 2 : 1, speedSlide], ["Cao độ", "0", ["Trầm", "Vừa", "Cao"], 1, 1], ["Âm lượng", "0 dB", ["Nhỏ", "Vừa", "To"], 1, 1]].map(
                ([label, val, items, on, slide], i) => (
                  <React.Fragment key={label as string}>
                    <div style={{ ...abs(284 + i * 243, 310, 226), display: "flex", justifyContent: "space-between", fontSize: 12, color: T.muted }}>
                      <span>{label as string}</span><b style={{ color: T.ink, fontVariantNumeric: "tabular-nums" }}>{val as string}</b>
                    </div>
                    <Seg x={284 + i * 243} y={332} w={226} items={items as string[]} on={on as number} slide={slide as number} />
                  </React.Fragment>
                ),
              )}
              <div style={{ ...abs(284, 384), fontSize: 13, color: T.muted, display: "flex", gap: 6, alignItems: "center" }}>
                <span style={{ transform: "rotate(-90deg)" }}><Icon name="chevron" size={14} /></span>Tinh chỉnh và mẹo
              </div>
              <div style={{ ...abs(284, 424, 712, 1), background: T.line }} />
              <Btn x={284} y={440} w={190}><Icon name="eye" size={16} />Máy đọc thành gì?</Btn>
              <Btn x={856} y={438} w={140} h={42} primary pressed={pressAt(f, S + 16)}>
                <Icon name="play" size={16} />{sent && f < S + 30 ? "Đang gửi…" : "Đọc thử"}<span style={{ fontSize: 12, opacity: 0.75 }}>⌘↵</span>
              </Btn>

              {/* tabs */}
              {[["history", "Bản đã đọc", 260, 150], ["list", "Kịch bản", 414, 118], ["chat", "Dùng với Claude", 536, 182]].map(([ic, label, x, w], i) => (
                <div key={label as string} style={{ ...abs(x as number, 522, w as number, 36), borderRadius: 8, display: "flex", alignItems: "center", gap: 8, padding: "0 12px",
                  background: tab === i ? T.panel : "transparent", color: tab === i ? T.ink : T.muted, fontWeight: tab === i ? 600 : 400, fontSize: 14 }}>
                  <Icon name={ic as string} size={16} />{label as string}
                  {i === 0 && sent ? <span style={{ fontSize: 12, color: T.muted }}>1</span> : null}
                </div>
              ))}

              {/* panel: results */}
              {tab === 0 && (!sent ? (
                <div style={{ ...abs(COL, 572, 760), background: T.panel, borderRadius: 14, padding: 16, color: T.muted, fontSize: 14 }}>
                  Chưa có bản nào. Chọn giọng, gõ câu rồi bấm Đọc thử.
                </div>
              ) : (
                <div style={{ ...abs(COL, 572 + (1 - take) * 8, 760, 78), opacity: take, background: T.panel, borderRadius: 14, display: "flex", alignItems: "center", gap: 14, padding: "0 16px" }}>
                  <span style={{ position: "relative", width: 40, height: 40, borderRadius: "50%", display: "grid", placeItems: "center", flex: "none",
                    background: takeState === "ok" ? T.accent : T.raised, color: takeState === "ok" ? T.onAccent : takeState === "wait" ? T.warn : T.muted }}>
                    {takeState === "ok" && [0, 7, 14].map((d) => {
                      const p = prog(f, S + 90 + d, S + 90 + d + 40);
                      return p > 0 && p < 1 ? <span key={d} style={{ position: "absolute", inset: 0, borderRadius: "50%", border: `1.5px solid ${T.accent}`, opacity: 0.5 * (1 - p), transform: `scale(${1 + p * 4})` }} /> : null;
                    })}
                    <Icon name={takeState === "ok" ? (playing ? "pause" : "play") : "clock"} size={18} fill={takeState === "ok"} color="currentColor" />
                  </span>
                  <div style={{ flex: 1, display: "flex", flexDirection: "column", gap: 6, minWidth: 0 }}>
                    <div style={{ display: "flex", gap: 10, alignItems: "baseline", fontSize: 14 }}>
                      <b style={{ whiteSpace: "nowrap" }}>Ngọc Linh</b><span style={{ color: T.muted, fontSize: 13, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>tốc độ 1,15× · {newText}</span>
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                      {takeState === "ok" ? (
                        <>
                          <Wave n={72} grow={grow} played={played} seed={2} />
                          <span style={{ fontSize: 12, color: T.muted, fontVariantNumeric: "tabular-nums" }}>0:0{Math.floor(played * 4)} / 0:04</span>
                        </>
                      ) : (
                        <div style={{ flex: 1, height: 4, borderRadius: 2, background: T.raised, overflow: "hidden" }}>
                          <div style={{ width: "30%", height: "100%", background: takeState === "wait" ? T.warn : T.muted, marginLeft: `${((f * 2.2) % 130) - 30}%` }} />
                        </div>
                      )}
                    </div>
                  </div>
                  <span style={{ fontSize: 12, display: "flex", gap: 4, alignItems: "center", color: takeState === "ok" ? T.ok : takeState === "wait" ? T.warn : T.muted, whiteSpace: "nowrap" }}>
                    <Icon name={takeState === "ok" ? "check" : "clock"} size={14} />
                    {takeState === "ok" ? "4,1 giây" : takeState === "wait" ? `Đang chờ lượt · ${Math.floor((f - S - 22) / 30)} giây` : "Đang đọc"}
                  </span>
                  <span style={{ width: 34, height: 34, display: "grid", placeItems: "center", borderRadius: 8, background: added ? T.raised : "transparent", color: T.ink,
                    transform: `scale(${1 - pressAt(f, K + 14) * 0.15})` }}>
                    <Icon name={added ? "check" : "plus"} size={16} />
                  </span>
                  <span style={{ width: 34, height: 34, display: "grid", placeItems: "center", color: T.ink }}><Icon name="download" size={16} /></span>
                </div>
              ))}

              {/* panel: script */}
              {tab === 1 && (
                <div style={{ ...abs(COL, 572, 760, 280), background: T.panel, borderRadius: 14, padding: 16 }}>
                  <div style={{ fontSize: 13, fontWeight: 600 }}>Kịch bản nhiều giọng</div>
                  <div style={{ fontSize: 12, color: T.muted, marginTop: 2 }}>Mỗi dòng bắt đầu bằng tag giọng. Bấm dấu + ở một bản đã đọc để thêm dòng.</div>
                  <div style={{ marginTop: 10, height: 140, borderRadius: 8, border: `1px solid ${T.lineStrong}`, background: T.bg, padding: "10px 12px",
                    fontFamily: T.mono, fontSize: 14, lineHeight: 1.7, whiteSpace: "pre-wrap" }}>
                    <span style={{ color: T.accent }}>[ngoc_linh | speed=1.15]</span> {newText}{"\n"}
                    <span style={{ color: T.accent }}>{line2.slice(0, 13)}</span>{line2.slice(13)}
                  </div>
                  <Btn x={16} y={214} w={190} primary pressed={pressAt(f, K + 148)}>
                    <Icon name="play" size={16} />{scriptRun ? "Đang dựng…" : "Nghe cả kịch bản"}
                  </Btn>
                </div>
              )}

              {/* panel: prompt for Claude */}
              {tab === 2 && (
                <div style={{ ...abs(COL, 572, 760, 420), background: T.panel, borderRadius: 14, padding: 16 }}>
                  <div style={{ fontSize: 12, color: T.muted }}>Prompt cho</div>
                  <Seg x={16} y={36} w={728} items={["Câu đang soạn", "Kịch bản"]} on={1} />
                  <div style={{ ...abs(16, 88), fontSize: 13, fontWeight: 600 }}>Việc cần làm <span style={{ color: T.muted, fontWeight: 400 }}>(không bắt buộc)</span></div>
                  <div style={{ ...abs(16, 110, 728, 38), borderRadius: 8, border: `1px solid ${T.lineStrong}`, background: T.bg, padding: "0 12px",
                    display: "flex", alignItems: "center", fontSize: 14 }}>Lồng tiếng video review điện thoại</div>
                  <div style={{ ...abs(16, 162), fontSize: 13, fontWeight: 600 }}>Prompt</div>
                  <div style={{ ...abs(16, 184, 728, 150), borderRadius: 10, background: T.bg, padding: 12, fontFamily: T.mono, fontSize: 13, lineHeight: 1.6,
                    whiteSpace: "pre-wrap", clipPath: `inset(0 0 ${(1 - promptReveal) * 100}% 0)` }}>
                    {"Việc: Lồng tiếng video review điện thoại.\nDùng archi-tts đọc kịch bản sau (synthesize_script), gửi mình file MP3 và SRT.\n\n[ngoc_linh | speed=1.15] " + newText + "\n[pham_tuyen] Còn đây là phần đánh giá chi tiết."}
                  </div>
                  <Btn x={16} y={350} w={190} primary pressed={pressAt(f, R + 84)}><Icon name="copy" size={16} />Sao chép prompt</Btn>
                  {copied && (
                    <span style={{ ...abs(222, 360), display: "flex", gap: 6, alignItems: "center", color: T.ok, fontSize: 14, opacity: prog(f, R + 84, R + 92) }}>
                      <Icon name="check" size={16} color={T.ok} />Đã chép, dán vào Claude là xong
                    </span>
                  )}
                </div>
              )}

              {/* voice menu */}
              {pickerOpen && (
                <div style={{ ...abs(284, 152, 420, 360), background: T.panel, border: `1px solid ${T.line}`, borderRadius: 14, boxShadow: "0 18px 40px rgb(0 0 0 / .4)",
                  opacity: popIn, transform: `scale(${0.98 + popIn * 0.02}) translateY(${(1 - popIn) * -4}px)`, transformOrigin: "top left", padding: 12 }}>
                  <div style={{ height: 36, borderRadius: 8, border: `1px solid ${T.lineStrong}`, outline: `2px solid ${T.accent}`, outlineOffset: 1, display: "flex",
                    alignItems: "center", gap: 8, padding: "0 10px", fontSize: 14, color: search ? T.ink : T.muted }}>
                    <Icon name="search" size={16} color={T.muted} />{search || "VD: Ngọc Huyền, kể chuyện"}
                    {Math.floor(f / 15) % 2 === 0 ? <span style={{ color: T.accent, marginLeft: -6 }}>|</span> : null}
                  </div>
                  <div style={{ display: "flex", gap: 6, marginTop: 10 }}>
                    {[["Tất cả", 17], ["Clone", 2], ["Nữ", 6], ["Nam", 9]].map(([l, n], i) => (
                      <span key={l} style={{ fontSize: 13, padding: "3px 10px", borderRadius: 999, border: `1px solid ${i === 0 ? T.lineStrong : T.line}`,
                        background: i === 0 ? T.raised : "transparent", color: i === 0 ? T.ink : T.muted, fontWeight: i === 0 ? 600 : 400 }}>{l} {n}</span>
                    ))}
                  </div>
                  <div style={{ position: "relative", height: 266, marginTop: 6, overflow: "hidden" }}>{rows}</div>
                </div>
              )}

              {f >= P - 4 && <Cursor x={cur.x} y={cur.y} clicks={clicks} show={cursorShow} />}
            </div>
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};
