import React from "react";
import { AbsoluteFill, Audio, Sequence, interpolate, staticFile } from "remotion";
import { Backdrop, Captions, StepRail } from "./kit";
import { AskClaude, Install, Intro, Outro } from "./scenes";
import { LEAD, LENGTH, SCENES, SPEECH, START, TOTAL } from "./timeline";
import { WEB_FRAMES, WebDemo } from "./WebDemo";
import { T } from "./theme";

/** Music sits under the voice: lower while someone speaks, fades in and out at the ends. */
const musicVolume = (f: number) => {
  const near = SPEECH.reduce((m, s) => Math.max(m, interpolate(f, [s.from - 8, s.from, s.to, s.to + 12], [0, 1, 1, 0], {
    extrapolateLeft: "clamp", extrapolateRight: "clamp" })), 0);
  const ends = Math.min(interpolate(f, [0, 30], [0, 1], { extrapolateRight: "clamp" }),
    interpolate(f, [TOTAL - 75, TOTAL], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }));
  return (0.55 - 0.33 * near) * ends;
};

export const Guide: React.FC = () => (
  <AbsoluteFill style={{ background: T.bg }}>
    <Backdrop />
    <Sequence from={START.intro} durationInFrames={LENGTH.intro}><Intro /></Sequence>
    <Sequence from={START.install} durationInFrames={LENGTH.install}><Install /></Sequence>
    <Sequence from={START.claude} durationInFrames={LENGTH.claude}><AskClaude /></Sequence>
    <Sequence from={START.open} durationInFrames={WEB_FRAMES}><WebDemo /></Sequence>
    <Sequence from={START.outro} durationInFrames={LENGTH.outro}><Outro /></Sequence>
    <StepRail />
    <Captions />
    {SCENES.map((s) => (
      <Sequence key={s.id} from={START[s.id] + LEAD}><Audio src={staticFile(s.file)} /></Sequence>
    ))}
    <Audio src={staticFile("music.mp3")} volume={musicVolume} />
  </AbsoluteFill>
);
