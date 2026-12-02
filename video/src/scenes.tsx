// Intro, install, "ask Claude" and outro scenes. The web walkthrough lives in WebDemo.tsx.
import React from "react";
import { AbsoluteFill, Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { PixelIcon } from "./brand";
import { Icon, Shell, prog, typed } from "./kit";
import { LENGTH } from "./timeline";
import { SNAPPY, SPRING, T } from "./theme";

const Bars: React.FC<{ n: number; height: number; color: string; seed?: number; playing?: boolean; progress?: number; dim?: string }> = ({
  n, height, color, seed = 1, playing = true, progress, dim,
}) => {
  const frame = useCurrentFrame();
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 3, height }}>
      {Array.from({ length: n }, (_, i) => {
        const base = 0.25 + 0.75 * Math.abs(Math.sin(i * 1.7 + seed) * Math.cos(i * 0.43 + seed * 2));
        const live = playing ? 0.75 + 0.25 * Math.sin(frame / 3 + i) : 1;
        const lit = progress === undefined || i / n < progress;
        return <span key={i} style={{ width: 4, borderRadius: 2, height: Math.max(3, base * live * height), background: lit ? color : dim ?? color }} />;
      })}
    </div>
  );
};

const Window: React.FC<{ title: string; w: number; h: number; children: React.ReactNode; icon?: string }> = ({ title, w, h, children, icon = "terminal" }) => (
  <div style={{ width: w, height: h, borderRadius: 20, background: T.panel, border: `1px solid ${T.line}`, overflow: "hidden",
    boxShadow: "0 40px 90px rgb(0 0 0 / .45)", display: "flex", flexDirection: "column" }}>
    <div style={{ height: 54, display: "flex", alignItems: "center", gap: 10, padding: "0 20px", borderBottom: `1px solid ${T.line}`, color: T.muted, fontSize: 20 }}>
      {["#f87171", "#f0a73a", "#4ade80"].map((c) => <span key={c} style={{ width: 14, height: 14, borderRadius: "50%", background: c, opacity: 0.8 }} />)}
      <span style={{ marginLeft: 14, display: "flex", gap: 10, alignItems: "center" }}><Icon name={icon} size={20} />{title}</span>
    </div>
    <div style={{ flex: 1, position: "relative" }}>{children}</div>
  </div>
);

export const Intro: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const word = spring({ frame: frame - 26, fps, config: SPRING });
  const tag = prog(frame, 44, 64);
  return (
    <Shell frames={LENGTH.intro}>
      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", fontFamily: T.font, color: T.ink }}>
        <div style={{ display: "flex", alignItems: "center", gap: 56 }}>
          <PixelIcon size={300} build={1.1} />
          <div>
            <div style={{ fontSize: 150, fontWeight: 700, letterSpacing: -3, lineHeight: 1, opacity: word, transform: `translateX(${(1 - word) * 40}px)` }}>
              archi-tts
            </div>
            <div style={{ marginTop: 22, display: "flex", alignItems: "center", gap: 22, opacity: tag, transform: `translateY(${(1 - tag) * 14}px)` }}>
              <span style={{ fontSize: 40, color: T.muted }}>Lồng tiếng tiếng Việt, chạy ngay trên máy Mac</span>
              <Bars n={14} height={44} color={T.accent} seed={3} />
            </div>
            <div style={{ marginTop: 26, fontSize: 24, color: T.muted, opacity: prog(frame, 70, 90), letterSpacing: 0.5 }}>Archi AI Labs</div>
          </div>
        </div>
      </AbsoluteFill>
    </Shell>
  );
};

const Step: React.FC<{ at: number; doneAt: number; children: React.ReactNode }> = ({ at, doneAt, children }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const p = spring({ frame: frame - at, fps, config: SNAPPY });
  if (frame < at) return null;
  const done = frame >= doneAt;
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 16, opacity: p, transform: `translateX(${(1 - p) * -16}px)`, fontSize: 28 }}>
      <span style={{ width: 30, display: "grid", placeItems: "center" }}>
        {done ? <Icon name="check" size={28} color={T.ok} stroke={3} />
          : <span style={{ width: 22, height: 22, borderRadius: "50%", border: `3px solid ${T.line}`, borderTopColor: T.muted,
            transform: `rotate(${frame * 18}deg)` }} />}
      </span>
      <span style={{ color: done ? T.ink : T.muted }}>{children}</span>
    </div>
  );
};

export const Install: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const ask = "Cài plugin archi-tts từ https://github.com/archi-ai-labs/archi-tts";
  const shown = typed(ask, frame, 16, 34);
  const caret = shown.length < ask.length || Math.floor(frame / 15) % 2 === 0;
  const box = spring({ frame: frame - 150, fps, config: SPRING });
  return (
    <Shell frames={LENGTH.install}>
      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", fontFamily: T.font, color: T.ink,
        transform: `scale(${interpolate(frame, [0, LENGTH.install], [1, 1.035])})` }}>
        <Window title="Claude Code" w={1260} h={640}>
          <div style={{ padding: "34px 40px", display: "flex", flexDirection: "column", gap: 22 }}>
            <div style={{ display: "flex", gap: 14, fontSize: 30, background: T.field, border: `1px solid ${T.lineStrong}`, borderRadius: 14, padding: "18px 22px" }}>
              <span style={{ color: T.accent, fontWeight: 700 }}>›</span>
              <span>{shown}<span style={{ opacity: caret ? 1 : 0, color: T.accent }}>▍</span></span>
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 16, paddingLeft: 8 }}>
              <Step at={84} doneAt={104}>Thêm marketplace <b>archi-ai-labs</b></Step>
              <Step at={100} doneAt={122}>Cài <b>archi-tts</b></Step>
              <Step at={116} doneAt={138}>Bật plugin</Step>
            </div>
            <div style={{ opacity: box, transform: `translateY(${(1 - box) * 20}px)`, marginTop: 6, borderRadius: 16, border: `1px solid ${T.line}`,
              background: T.bg, padding: "20px 24px", display: "flex", flexDirection: "column", gap: 16 }}>
              <div style={{ fontSize: 26 }}>Mở phiên mới: archi-tts tự cài <b style={{ color: T.accent }}>bản lite</b> ở nền, vài phút là xong.</div>
              <div style={{ display: "flex", gap: 12 }}>
                {["15 giọng có sẵn", "~1,3 GB ổ đĩa", "Mac Apple Silicon"].map((c, i) => (
                  <span key={c} style={{ fontSize: 22, padding: "6px 16px", borderRadius: 999, border: `1px solid ${T.lineStrong}`, color: T.muted,
                    opacity: prog(frame, 162 + i * 8, 176 + i * 8) }}>{c}</span>
                ))}
              </div>
            </div>
          </div>
        </Window>
      </AbsoluteFill>
    </Shell>
  );
};

export const AskClaude: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const user = spring({ frame: frame - 8, fps, config: SPRING });
  const tool = spring({ frame: frame - 40, fps, config: SPRING });
  const done = frame >= 84;
  const reply = spring({ frame: frame - 92, fps, config: SPRING });
  const mp3 = spring({ frame: frame - 102, fps, config: SNAPPY });
  const srt = spring({ frame: frame - 114, fps, config: SNAPPY });
  const playP = prog(frame, 124, 124 + 90, (t) => t);
  return (
    <Shell frames={LENGTH.claude}>
      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", fontFamily: T.font, color: T.ink }}>
        <Window title="Claude" w={1260} h={660} icon="chat">
          <div style={{ padding: "30px 40px", display: "flex", flexDirection: "column", gap: 22 }}>
            <div style={{ alignSelf: "flex-end", maxWidth: 820, background: T.raised, border: `1px solid ${T.line}`, borderRadius: "20px 20px 6px 20px",
              padding: "18px 24px", fontSize: 28, lineHeight: 1.45, opacity: user, transform: `translateY(${(1 - user) * 18}px)` }}>
              Đọc giúp mình câu “Chào mừng các bạn quay lại kênh!” bằng giọng Ngọc Huyền, gửi file MP3.
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 14, fontSize: 24, opacity: tool, color: T.muted }}>
              <span style={{ display: "flex", gap: 10, alignItems: "center", border: `1px solid ${T.line}`, borderRadius: 12, padding: "8px 16px", fontFamily: T.mono }}>
                {done ? <Icon name="check" size={22} color={T.ok} stroke={3} />
                  : <span style={{ width: 18, height: 18, borderRadius: "50%", border: `3px solid ${T.line}`, borderTopColor: T.muted, transform: `rotate(${frame * 18}deg)` }} />}
                archi-tts · speak
              </span>
              <span style={{ opacity: done ? 1 : 0 }}>xong trong 1,8 giây</span>
            </div>
            <div style={{ fontSize: 28, opacity: reply }}>Xong rồi! File của bạn:</div>
            <div style={{ display: "flex", gap: 18 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 18, padding: "16px 22px", borderRadius: 16, background: T.bg, border: `1px solid ${T.line}`,
                opacity: mp3, transform: `scale(${0.94 + mp3 * 0.06})` }}>
                <span style={{ width: 52, height: 52, borderRadius: "50%", background: T.accent, display: "grid", placeItems: "center" }}>
                  <Icon name={playP > 0 && playP < 1 ? "pause" : "play"} size={24} color={T.onAccent} fill />
                </span>
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  <span style={{ fontSize: 24, fontWeight: 600 }}>welcome.mp3</span>
                  <Bars n={34} height={30} color={T.accent} dim={T.lineStrong} seed={5} playing={false} progress={playP} />
                </div>
                <span style={{ fontSize: 22, color: T.muted, fontVariantNumeric: "tabular-nums" }}>0:0{Math.min(3, Math.floor(playP * 3))} / 0:03</span>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 14, padding: "16px 22px", borderRadius: 16, background: T.bg, border: `1px solid ${T.line}`,
                opacity: srt, transform: `scale(${0.94 + srt * 0.06})` }}>
                <Icon name="file" size={34} color={T.muted} />
                <div style={{ display: "flex", flexDirection: "column" }}>
                  <span style={{ fontSize: 24, fontWeight: 600 }}>welcome.srt</span>
                  <span style={{ fontSize: 20, color: T.muted }}>Phụ đề</span>
                </div>
              </div>
            </div>
          </div>
        </Window>
      </AbsoluteFill>
    </Shell>
  );
};

export const Outro: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const logo = spring({ frame: frame - 4, fps, config: SPRING });
  const wipe = prog(frame, 6, 34);
  const url = spring({ frame: frame - 34, fps, config: SPRING });
  return (
    <Shell frames={LENGTH.outro + 30}>
      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", gap: 44, fontFamily: T.font, color: T.ink }}>
        <Img src={staticFile("brand/archi-tts-logo-dark.svg")} style={{ height: 210, opacity: logo,
          clipPath: `inset(0 ${(1 - wipe) * 100}% 0 0)` }} />
        <div style={{ display: "flex", alignItems: "center", gap: 16, fontSize: 36, padding: "16px 30px", borderRadius: 999,
          border: `1.5px solid ${T.lineStrong}`, opacity: url, transform: `translateY(${(1 - url) * 16}px)` }}>
          <Icon name="link" size={28} color={T.muted} /> github.com/archi-ai-labs/archi-tts
        </div>
        <div style={{ display: "flex", gap: 18 }}>
          {[["Bản lite", "15 giọng có sẵn"], ["Bản full", "thêm giọng clone, đổi cảm xúc"]].map(([a, b], i) => (
            <div key={a} style={{ fontSize: 26, padding: "12px 24px", borderRadius: 14, background: T.panel, border: `1px solid ${T.line}`,
              opacity: prog(frame, 50 + i * 10, 66 + i * 10), transform: `translateY(${(1 - prog(frame, 50 + i * 10, 66 + i * 10)) * 12}px)` }}>
              <b style={{ color: i ? T.accent : T.ink }}>{a}</b> <span style={{ color: T.muted }}>· {b}</span>
            </div>
          ))}
        </div>
        <Img src={staticFile("brand/archi-labs-logo-dark.svg")} style={{ height: 64, marginTop: 20, opacity: prog(frame, 74, 94) * 0.9 }} />
      </AbsoluteFill>
    </Shell>
  );
};
