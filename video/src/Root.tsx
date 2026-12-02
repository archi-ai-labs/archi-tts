import React from "react";
import { Composition, Still } from "remotion";
import { Banner } from "./Banner";
import { Guide } from "./Guide";
import { FPS, TOTAL } from "./timeline";

export const Root: React.FC = () => (
  <>
    <Composition id="Guide" component={Guide} durationInFrames={TOTAL} fps={FPS} width={1920} height={1080} />
    <Still id="Banner" component={Banner} width={1280} height={400} />
  </>
);
