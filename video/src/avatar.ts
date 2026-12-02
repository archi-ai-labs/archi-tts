// @ts-nocheck
// Voice avatars: copied from avatar() in src/archi_tts/web_static/index.html so the video shows the same people.
// Keep in sync when the page changes (the page is the source of truth).
const AV = {
  bg: ["#2f3f85", "#3a4a8c", "#8fa3e0", "#c9d3f0"],
  cloth: ["#f4f6fb", "#121a40", "#8fa3e0", "#1d2b64", "#6d7fc4", "#4f7a6a", "#9b4a5a"],
  skin: ["#f6d7bd", "#eec39c", "#d9a47c", "#b97d58"],
  hair: ["#121a40", "#2b211d", "#4a3127", "#6b4a35", "#8a8f9e"],
  ink: "#121a40", lens: "#dfe6f7", blush: "#f0a0a0", pearl: "#f4f6fb", shirt: "#f4f6fb",
  phones: "#e0a73a", phonesDark: "#a8741c",
};
const shade = (hex, k) => "#" + [1, 3, 5].map(i => Math.round(parseInt(hex.slice(i, i + 2), 16) * k).toString(16).padStart(2, "0")).join("");
export function avatar(v: { id: string; gender: string; engine: string }): string {
  let h = 2166136261;
  for (const ch of v.id) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0;
  const rand = () => (h = Math.imul(h ^ (h >>> 15), 2246822519) >>> 0, (h >>> 0) / 4294967296);
  const pick = a => a[Math.floor(rand() * a.length)], chance = p => rand() < p;
  const female = v.gender === "nữ", clone = v.engine === "omnivoice";
  const bg = pick(AV.bg), skin = pick(AV.skin), hair = pick(AV.hair);
  let cloth = pick(AV.cloth); if (cloth === bg) cloth = AV.cloth[(AV.cloth.indexOf(cloth) + 1) % AV.cloth.length];
  const fold = shade(cloth, cloth === "#121a40" ? 1.6 : .78);
  const style = pick(female ? ["long", "bangs", "bob", "bun", "pony"] : ["short", "part", "spiky", "buzz", "curly"]);
  const outfit = pick(female ? ["tee", "shirt", "aodai", "hoodie", "jacket"] : ["tee", "shirt", "tie", "hoodie", "jacket"]);
  const lip = female ? "#c4506a" : "#9a4a4a";

  const g = new Map(), px = (x, y, c) => g.set(y * 20 + x, c);
  const rect = (x0, y0, x1, y1, c) => { for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) px(x, y, c); };
  const H = (x0, y0, x1, y1) => rect(x0, y0, x1, y1, hair);

  // body: shoulders, arms with a fold line, neck
  rect(5, 12, 14, 12, cloth); rect(4, 13, 15, 13, cloth); rect(3, 14, 16, 19, cloth);
  rect(5, 15, 5, 19, fold); rect(14, 15, 14, 19, fold);
  rect(9, 11, 10, 12, skin);
  if (style === "long" || style === "bangs") { H(6, 5, 7, 13); H(12, 5, 13, 13); }
  ({
    tee: () => { px(9, 13, skin); px(10, 13, skin); if (female && chance(.6)) { px(8, 13, AV.pearl); px(9, 14, AV.pearl); px(10, 14, AV.pearl); px(11, 13, AV.pearl); } },
    shirt: () => { const c = AV.shirt === cloth ? "#dfe6f7" : AV.shirt; rect(8, 12, 11, 19, c); px(9, 12, skin); px(10, 12, skin); px(9, 13, skin); px(10, 13, skin);
      px(8, 13, fold); px(11, 13, fold); px(10, 15, fold); px(10, 17, fold); px(10, 19, fold); },
    tie: () => { rect(8, 12, 11, 19, AV.shirt === cloth ? "#dfe6f7" : AV.shirt); px(9, 12, skin); px(10, 12, skin);
      const t = pick(["#9b4a5a", "#121a40", "#4f7a6a", "#3a4a8c"]); rect(9, 13, 10, 13, t); rect(9, 14, 10, 17, shade(t, 1.15)); px(9, 18, t); px(10, 18, t); },
    jacket: () => { rect(8, 12, 11, 19, AV.shirt); px(9, 12, skin); px(10, 12, skin); px(8, 13, fold); px(8, 14, fold); px(11, 13, fold); px(11, 14, fold);
      rect(8, 15, 8, 19, cloth); rect(11, 15, 11, 19, cloth); },
    hoodie: () => { rect(7, 11, 8, 12, fold); rect(11, 11, 12, 12, fold); rect(9, 12, 10, 12, skin); px(8, 14, AV.pearl); px(8, 15, AV.pearl); px(11, 14, AV.pearl); px(11, 15, AV.pearl); },
    aodai: () => { rect(9, 11, 10, 11, cloth); px(8, 11, cloth); px(11, 11, cloth); rect(9, 12, 10, 12, cloth);
      const a = cloth === "#e0a73a" ? AV.ink : AV.pearl; px(11, 12, a); px(12, 13, a); px(13, 14, a); px(13, 15, a); },
  })[outfit]();

  // head: rounded 6×7, ears unless hair covers them
  if (!["long", "bangs", "bob"].includes(style)) { px(6, 7, skin); px(13, 7, skin); }
  rect(8, 4, 11, 4, skin); rect(7, 5, 12, 9, skin); rect(8, 10, 11, 10, skin);

  ({
    short: () => { H(8, 3, 11, 3); H(7, 4, 12, 4); px(7, 5, hair); px(12, 5, hair); },
    part: () => { H(7, 3, 11, 3); H(7, 4, 12, 4); H(7, 5, 9, 5); px(12, 5, hair); },
    spiky: () => { px(8, 2, hair); px(10, 2, hair); px(12, 2, hair); H(7, 3, 12, 4); px(7, 5, hair); px(12, 5, hair); },
    buzz: () => { H(8, 4, 11, 4); px(7, 5, hair); px(12, 5, hair); },
    curly: () => { H(8, 2, 11, 2); H(6, 3, 13, 4); H(6, 5, 7, 5); H(12, 5, 13, 5); px(6, 6, hair); px(13, 6, hair); },
    long: () => { H(8, 3, 11, 3); H(7, 4, 12, 4); H(7, 5, 8, 5); H(11, 5, 12, 5); },
    bangs: () => { H(8, 3, 11, 3); H(7, 4, 12, 5); },
    bob: () => { H(7, 3, 12, 3); H(6, 4, 13, 5); H(6, 6, 7, 9); H(12, 6, 13, 9); },
    bun: () => { H(9, 1, 10, 1); H(8, 2, 11, 2); H(8, 3, 11, 3); H(7, 4, 12, 4); px(7, 5, hair); px(12, 5, hair); },
    pony: () => { H(8, 3, 11, 3); H(7, 4, 12, 4); H(7, 5, 9, 5); px(12, 5, hair); H(13, 4, 14, 4); H(14, 5, 14, 10); },
  })[style]();

  // face
  const glasses = chance(.25);
  if (!glasses && chance(.5)) { rect(7, 6, 8, 6, hair); rect(11, 6, 12, 6, hair); }
  px(8, 7, AV.ink); px(11, 7, AV.ink);
  if (glasses) { rect(7, 7, 12, 7, AV.ink); px(8, 7, AV.lens); px(11, 7, AV.lens); }
  if (!female && chance(.35)) { H(7, 8, 12, 9); H(8, 10, 11, 10); }              // beard
  else if (!female && chance(.3)) H(8, 8, 11, 8);                                 // moustache
  if (female && chance(.7)) { px(7, 8, AV.blush); px(12, 8, AV.blush); }
  if (chance(.4)) { px(8, 9, lip); px(9, 9, "#ffffff"); px(10, 9, "#ffffff"); px(11, 9, lip); }   // grin
  else { px(9, 9, lip); px(10, 9, lip); }
  if (female && (style === "bun" || style === "pony" || style === "short") && chance(.7)) { px(6, 8, AV.pearl); if (style === "bun") px(13, 8, AV.pearl); }
  if (clone) {                                                                    // headphones
    rect(7, 1, 12, 1, AV.phones); px(6, 2, AV.phones); px(13, 2, AV.phones); rect(5, 3, 5, 4, AV.phones); rect(14, 3, 14, 4, AV.phones);
    rect(4, 5, 6, 8, AV.phones); rect(13, 5, 15, 8, AV.phones); rect(6, 5, 6, 8, AV.phonesDark); rect(13, 5, 13, 8, AV.phonesDark);
  }

  // One path per colour, horizontal runs merged (same trick as brand/build.py, no seams when scaled).
  const runs = {};
  for (let y = 0; y < 20; y++) for (let x = 0; x < 20;) {
    const c = g.get(y * 20 + x);
    if (!c) { x++; continue; }
    let w = 1; while (x + w < 20 && g.get(y * 20 + x + w) === c) w++;
    (runs[c] ||= []).push(`M${x} ${y}h${w}v1h-${w}z`); x += w;
  }
  const paths = Object.entries(runs).map(([c, d]) => `<path fill="${c}" d="${d.join("")}"/>`).join("");
  return `<svg viewBox="0 0 20 20" aria-hidden="true" shape-rendering="crispEdges"><rect width="20" height="20" fill="${bg}"/>${paths}</svg>`;
}