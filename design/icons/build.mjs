// Draws every icon into data/icons.json, the one file both apps read. Run: npm install && node build.mjs
// Rules are in ICONS.md. Add an icon by adding one entry to ICONS below, then run this.
import fs from "node:fs";
import paper from "paper";
import { PaperOffset } from "paperjs-offset";
import svgpath from "svgpath";
import motion from "./motion.mjs";

paper.setup(new paper.Size(24, 24));
const W = 2; // line weight, the same in every icon
const TINT = 0.22; // how strong the soft fill inside a closed shape is
const HALF = W / 2;

// ---- shapes -------------------------------------------------------------------------------------------------------
const circle = (cx, cy, r) => `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`;
const rrect = (x, y, w, h, r) =>
  `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${-(w - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${-r}v${-(h - 2 * r)}a${r} ${r} 0 0 1 ${r} ${-r}Z`;
const rotate = (d, deg, cx = 12, cy = 12) => svgpath(d).rotate(deg, cx, cy).round(2).toString();
const mirror = (d) => svgpath(d).scale(-1, 1).translate(24, 0).round(2).toString();

// A circle with a mark in it (add, check, close): the ring is the body.
const ring = circle(12, 12, 8.3);

// ---- the gear is built in code: a disc with six rounded teeth ---------------------------------------------------
function gear() {
  let shape = new paper.Path(circle(12, 12, 6.5));
  for (let i = 0; i < 6; i++) {
    const tooth = new paper.Path(rotate(rrect(10.1, 2.6, 3.8, 5.4, 1.4), i * 60));
    shape = shape.unite(tooth);
  }
  return svgpath(shape.pathData).round(2).toString();
}

// ---- the icons ----------------------------------------------------------------------------------------------------
// body:  one closed outline (the part a product may fill), lines: open strokes, dots: filled circles [cx, cy, r].
// solid: the bold twin. filled shapes and lines are joined; cutLines and cutShapes are cut out of them.
const ICONS = {
  home: {
    body: "M4.5 11.4c0-.9.4-1.7 1.1-2.2l5-3.9c.8-.6 1.9-.6 2.8 0l5 3.9c.7.5 1.1 1.3 1.1 2.2V17a3.5 3.5 0 0 1-3.5 3.5h-8A3.5 3.5 0 0 1 4.5 17Z",
    lines: ["M10 20.5v-3.2a2 2 0 0 1 4 0v3.2"],
    solid: { filled: ["M4.5 11.4c0-.9.4-1.7 1.1-2.2l5-3.9c.8-.6 1.9-.6 2.8 0l5 3.9c.7.5 1.1 1.3 1.1 2.2V17a3.5 3.5 0 0 1-3.5 3.5h-8A3.5 3.5 0 0 1 4.5 17Z"], cutShapes: ["M9.9 22.5v-5.2a2.1 2.1 0 0 1 4.2 0v5.2Z"] },
  },
  library: {
    body: rrect(3, 5.5, 3.5, 14.5, 1.75),
    lines: [rrect(9.5, 4, 3.5, 16, 1.75), rotate(rrect(16.5, 8.5, 3.5, 11.5, 1.75), 10, 16.5, 20)],
    solid: { filled: [rrect(3, 5.5, 3.5, 14.5, 1.75), rrect(9.5, 4, 3.5, 16, 1.75), rotate(rrect(16.5, 8.5, 3.5, 11.5, 1.75), 10, 16.5, 20)], cutLines: ["M2 10h12"] },
  },
  inbox: {
    body: "M3.5 13.5 5.9 6.4A2 2 0 0 1 7.8 5h8.4a2 2 0 0 1 1.9 1.4l2.4 7.1V17.5a3 3 0 0 1-3 3h-12a3 3 0 0 1-3-3Z",
    lines: ["M3.5 13.5H8l1 2.5h6l1-2.5h4.5"],
    solid: { filled: ["M3.5 13.5 5.9 6.4A2 2 0 0 1 7.8 5h8.4a2 2 0 0 1 1.9 1.4l2.4 7.1V17.5a3 3 0 0 1-3 3h-12a3 3 0 0 1-3-3Z"], cutLines: ["M2 13.5H8l1 2.5h6l1-2.5h6"] },
  },
  sources: {
    body: rrect(3.25, 3.25, 7, 7, 2.6),
    lines: [rrect(13.75, 3.25, 7, 7, 2.6), rrect(3.25, 13.75, 7, 7, 2.6), rrect(13.75, 13.75, 7, 7, 2.6)],
    solid: { filled: [rrect(3.25, 3.25, 7, 7, 2.6), rrect(13.75, 3.25, 7, 7, 2.6), rrect(3.25, 13.75, 7, 7, 2.6), rrect(13.75, 13.75, 7, 7, 2.6)] },
  },
  settings: { body: gear(), lines: [circle(12, 12, 2.6).replace("Z", "")] },
  add: { body: ring, lines: ["M12 8.5v7M8.5 12h7"] },
  back: { lines: ["M14.5 5.5 8 12l6.5 6.5"] },
  down: { lines: ["M5.5 9.5 12 16l6.5-6.5"] },
  up: { lines: ["M12 18.5v-12", "M7.5 11 12 6.5l4.5 4.5"] },
  bolt: { body: "M13.2 3.5 6.2 13h5.1l-.9 7.5 7.4-10h-5.2Z" },
  star: { body: "M12 4.5L14.29 9.74L19.99 10.3L15.71 14.11L16.94 19.7L12 16.8L7.06 19.7L8.29 14.11L4.01 10.3L9.71 9.74Z" },
  heart: { body: "M12 19.5C5.5 15 4 11.5 4 9a4 4 0 0 1 8-1.2A4 4 0 0 1 20 9c0 2.5-1.5 6-8 10.5Z" },
  bell: { body: "M6.5 15V10.5a5.5 5.5 0 0 1 11 0V15l1.5 1.5H5Z", lines: ["M10 19.3a2.2 2.2 0 0 0 4 0"] },
  globe: { body: circle(12, 12, 8), lines: ["M4 12h16", "M12 4c-3.4 3-3.4 13 0 16c3.4-3 3.4-13 0-16"] },
  shield: { body: "M12 3.8 5.5 6.3v5.2c0 4 2.7 7 6.5 8.7 3.8-1.7 6.5-4.7 6.5-8.7V6.3Z", lines: ["M9.2 12l2 2 3.6-3.8"] },
  forward: { lines: ["M9.5 5.5 16 12l-6.5 6.5"] },
  refresh: { lines: ["M19.24 13.94A7.5 7.5 0 1 1 18.50 8.25"], solids: ["M19.00 9.12L16.51 8.01L19.28 6.41Z"] },
  restore: { lines: [mirror("M19.24 13.94A7.5 7.5 0 1 1 18.50 8.25")], solids: [mirror("M19.00 9.12L16.51 8.01L19.28 6.41Z")] },
  download: { body: rrect(4.5, 14, 15, 6, 3), lines: ["M12 4.5v9", "M8.5 10.3l3.5 3.5 3.5-3.5"] },
  share: { body: "M8.5 10.5H7.5A3 3 0 0 0 4.5 13.5V17a3 3 0 0 0 3 3h9a3 3 0 0 0 3-3v-3.5a3 3 0 0 0-3-3h-1Z", lines: ["M12 14.5V4M8.5 7.5 12 4l3.5 3.5"] },
  trash: {
    body: "M6.5 7.5l.8 10.3a2.5 2.5 0 0 0 2.5 2.2h4.4a2.5 2.5 0 0 0 2.5-2.2l.8-10.3Z",
    lines: ["M4.5 6.5h15", "M9.5 6.5V5a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1.5"],
  },
  folder: { body: "M3.5 8a3 3 0 0 1 3-3h2.6a2 2 0 0 1 1.5.7L12 7.5h5.5a3 3 0 0 1 3 3V16.5a3 3 0 0 1-3 3h-11a3 3 0 0 1-3-3Z" },
  "folder-add": { body: "M3.5 8a3 3 0 0 1 3-3h2.6a2 2 0 0 1 1.5.7L12 7.5h5.5a3 3 0 0 1 3 3V16.5a3 3 0 0 1-3 3h-11a3 3 0 0 1-3-3Z", lines: ["M12 11.5v5M9.5 14h5"] },
  filter: { body: "M4.8 6.2A1.2 1.2 0 0 1 5.8 4.5h12.4a1.2 1.2 0 0 1 1 1.7L14.3 12.6V18a1.5 1.5 0 0 1-.8 1.3l-2 1.1a1.2 1.2 0 0 1-1.8-1V12.6Z" },
  order: { lines: ["M4 6.5h16", "M4 12h11", "M4 17.5h6"] },
  // Two tracks with a solid knob on each: the knob covers the track, so it can slide without leaving a gap.
  sliders: { lines: ["M4 8h16", "M4 16h16"], dots: [[14.5, 8, 2.6], [9.5, 16, 2.6]] },
  search: { body: circle(10.5, 10.5, 6.3), lines: ["M15.4 15.4l4.1 4.1"] },
  bookmark: {
    body: "M7 6.5A2.5 2.5 0 0 1 9.5 4h5A2.5 2.5 0 0 1 17 6.5v12.1c0 .6-.7 1-1.2.6L12 16.3l-3.8 2.9c-.5.4-1.2 0-1.2-.6Z",
    solid: { filled: ["M7 6.5A2.5 2.5 0 0 1 9.5 4h5A2.5 2.5 0 0 1 17 6.5v12.1c0 .6-.7 1-1.2.6L12 16.3l-3.8 2.9c-.5.4-1.2 0-1.2-.6Z"] },
  },
  "bookmark-off": { body: "M7 6.5A2.5 2.5 0 0 1 9.5 4h5A2.5 2.5 0 0 1 17 6.5v12.1c0 .6-.7 1-1.2.6L12 16.3l-3.8 2.9c-.5.4-1.2 0-1.2-.6Z", lines: ["M4.5 4.5l15 15"] },
  check: { body: ring, lines: ["M8 12.3l2.8 2.8L16 9.5"], solid: { filled: [ring], cutLines: ["M8 12.3l2.8 2.8L16 9.5"] } },
  tick: { lines: ["M5 12.8 9.5 17.3 19 7.2"] },
  clock: { body: ring, lines: ["M12 7.5v4.8l3 2"] },
  more: { dots: [[5.5, 12, 1.7], [12, 12, 1.7], [18.5, 12, 1.7]] },
  play: { body: "M8.5 6.3c0-1 1.1-1.6 1.9-1.1l8 5.7c.7.5.7 1.7 0 2.2l-8 5.7c-.8.5-1.9-.1-1.9-1.1Z", solid: { filled: ["M8.5 6.3c0-1 1.1-1.6 1.9-1.1l8 5.7c.7.5.7 1.7 0 2.2l-8 5.7c-.8.5-1.9-.1-1.9-1.1Z"] } },
  pause: { body: rrect(6.5, 5, 3.5, 14, 1.75), lines: [rrect(14, 5, 3.5, 14, 1.75)] },
  previous: { body: "M18.5 6.3c0-1-1.1-1.6-1.9-1.1l-5.7 4.2a3 3 0 0 0 0 4.8l5.7 4.2c.8.5 1.9-.1 1.9-1.1Z", lines: ["M6.5 5.5v13"] },
  next: { body: "M5.5 6.3c0-1 1.1-1.6 1.9-1.1l5.7 4.2a3 3 0 0 1 0 4.8l-5.7 4.2c-.8.5-1.9-.1-1.9-1.1Z", lines: ["M17.5 5.5v13"] },
  keyboard: { body: rrect(3, 6, 18, 12, 3.5), lines: ["M8 14.5h8"], dots: [[7, 9.8, 1], [10.33, 9.8, 1], [13.67, 9.8, 1], [17, 9.8, 1]] },
  server: {
    body: rrect(3.5, 4, 17, 6, 3),
    lines: [rrect(3.5, 14, 17, 6, 3)],
    dots: [[7.5, 7, 1], [7.5, 17, 1]],
    solid: { filled: [rrect(3.5, 4, 17, 6, 3), rrect(3.5, 14, 17, 6, 3)], cutShapes: [circle(7.5, 7, 1.2), circle(7.5, 17, 1.2)] },
  },
  sparkles: {
    body: "M10 4.2c.7 3.4 2.4 5.3 5.8 6-3.4.7-5.1 2.6-5.8 6-.7-3.4-2.4-5.3-5.8-6 3.4-.7 5.1-2.6 5.8-6Z",
    lines: ["M17.6 14.4c.35 1.7 1.1 2.4 2.7 2.7-1.6.3-2.35 1-2.7 2.7-.35-1.7-1.1-2.4-2.7-2.7 1.6-.3 2.35-1 2.7-2.7Z"],
  },
  // Two chat bubbles: the front one is closed, the one behind it is only its top and right edge (people talking).
  chats: {
    body: "M6.5 9h6a3 3 0 0 1 3 3v2.5a3 3 0 0 1-3 3H9.5l-3 2.7v-2.7a3 3 0 0 1-3-3V12a3 3 0 0 1 3-3Z",
    lines: ["M9.5 5.5h7a3 3 0 0 1 3 3v3"],
  },
  list: { lines: ["M9 6.5h11", "M9 12h11", "M9 17.5h11"], dots: [[4.5, 6.5, 1.1], [4.5, 12, 1.1], [4.5, 17.5, 1.1]] },
  warning: {
    body: "M10.3 5.6a2 2 0 0 1 3.4 0l7 11.6a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3Z",
    lines: ["M12 10v3.5"],
    dots: [[12, 16.7, 1.1]],
    solid: { filled: ["M10.3 5.6a2 2 0 0 1 3.4 0l7 11.6a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3Z"], cutLines: ["M12 10v3.5"], cutShapes: [circle(12, 16.7, 1.2)] },
  },
  swap: { lines: ["M4 8h15.5M16 4.5 19.5 8 16 11.5M20 16H4.5M8 12.5 4.5 16 8 19.5"] },
  close: { body: ring, lines: ["M9 9l6 6M15 9l-6 6"], solid: { filled: [ring], cutLines: ["M9 9l6 6M15 9l-6 6"] } },
  zip: { body: "M5.5 9h13v8a3 3 0 0 1-3 3h-7a3 3 0 0 1-3-3Z", lines: [rrect(3.5, 4, 17, 5, 2), "M10 13h4"] },
  image: { body: rrect(3.5, 4.5, 17, 15, 4.5), lines: [circle(15.5, 9.5, 1.6), "M4 17.2l4.9-4.5a1.5 1.5 0 0 1 2 0l5.6 5.2"] },
  book: {
    body: rrect(5, 3.5, 14, 17, 4.5),
    lines: ["M9.5 8.5h5", "M9.5 12h3"],
    solid: { filled: [rrect(5, 3.5, 14, 17, 4.5)], cutShapes: [rrect(8.5, 8, 7, 2, 1), rrect(8.5, 12, 7, 2, 1)] },
  },
  headphones: { lines: ["M3.5 16V12a8.5 8.5 0 0 1 17 0v4", rrect(3.5, 13, 4, 7, 2), rrect(16.5, 13, 4, 7, 2)] },
  qr: {
    body: rrect(3.5, 3.5, 6.5, 6.5, 2),
    lines: [rrect(14, 3.5, 6.5, 6.5, 2), rrect(3.5, 14, 6.5, 6.5, 2), "M14.5 14.5h.01M20 14.5h.01M17.25 17.25h.01M14.5 20h.01M20 20h.01"],
  },
  lock: {
    body: rrect(5, 10.5, 14, 10, 3.5),
    lines: ["M8 10.5V8a4 4 0 0 1 8 0v2.5", "M12 14.5v2"],
    solid: { filled: [rrect(5, 10.5, 14, 10, 3.5)], lines: ["M8 10.5V8a4 4 0 0 1 8 0v2.5"], cutLines: ["M12 14.5v2"] },
  },
};

// ---- writing the files --------------------------------------------------------------------------------------------
const expand = (d) => PaperOffset.offsetStroke(new paper.CompoundPath(d), HALF, { cap: "round", join: "round" });
const grow = (d) => {
  // A filled shape plus its own line weight, so corners round off like the outline icon's do.
  return new paper.CompoundPath(d).unite(expand(d));
};

function solidPath({ filled = [], lines = [], cutLines = [], cutShapes = [] }) {
  let shape = null;
  for (const part of [...filled.map(grow), ...lines.map(expand)]) shape = shape ? shape.unite(part) : part;
  // The cuts are joined first, then taken out in one go: taking out two lines one after the other left a bow-tie in book-solid.
  const cuts = [...cutLines.map(expand), ...cutShapes.map((d) => new paper.CompoundPath(d))];
  if (cuts.length) shape = shape.subtract(cuts.reduce((all, cut) => all.unite(cut)));
  return svgpath(shape.pathData).round(2).toString();
}

// Icons are drawn small and enlarged here, so they fill the canvas like the Solar ones did. Each one grows by SCALE, or less when
// that would push its centre lines past 2.5 and 21.5 (so the line stays inside 1.5 to 22.5). It is also centred on 12, 12.
// Only the shapes grow, not the line.
const SCALE = 1.3;
const LIMIT = 19;
function enlarge(icon) {
  const shapes = [icon.body, ...(icon.lines ?? []), ...(icon.dots ?? []).map(([cx, cy, r]) => circle(cx, cy, r)), ...(icon.solids ?? [])].filter(Boolean);
  const box = shapes.map((d) => new paper.CompoundPath(d).bounds).reduce((a, b) => a.unite(b));
  const k = Math.min(SCALE, LIMIT / Math.max(box.width, box.height));
  const [mx, my] = [box.center.x, box.center.y];
  const big = (d) => svgpath(d).translate(-mx, -my).scale(k).translate(12, 12).round(2).toString();
  const bigAll = (list = []) => list.map(big);
  return {
    // Where the drawing was moved to, so a move written in drawing coordinates can be turned into final ones.
    place: { mx, my, k },
    body: icon.body && big(icon.body),
    lines: bigAll(icon.lines),
    dots: (icon.dots ?? []).map(([cx, cy, r]) => [12 + (cx - mx) * k, 12 + (cy - my) * k, r * k]),
    solids: bigAll(icon.solids),
    solid: icon.solid && Object.fromEntries(Object.entries(icon.solid).map(([name, list]) => [name, bigAll(list)])),
  };
}

const round = (n) => Math.round(n * 100) / 100;
const resolved = {};
const checks = []; // [name, d, move, pad] for the overflow check at the end

// A move written in drawing coordinates, turned into final ones (the drawing was moved and scaled by `place`).
function finalMove(spec = {}, { mx, my, k }) {
  const [px, py] = spec.pivot ?? [mx, my];
  return {
    pivot: [round(12 + (px - mx) * k), round(12 + (py - my) * k)],
    rotate: spec.rotate ?? 0,
    sx: spec.sx ?? 0,
    sy: spec.sy ?? 0,
    bs: spec.bs ?? 0,
    x: round((spec.x ?? 0) * k),
    y: round((spec.y ?? 0) * k),
    shape: spec.shape ?? "bump",
    delay: spec.delay ?? 0,
    span: spec.span ?? 1,
  };
}

// A path as plain M, L, C and Z in absolute numbers, so the apps need no SVG reader for arcs and relative commands.
function plain(d) {
  const shape = new paper.CompoundPath(d);
  let out = "";
  for (const path of shape.children ?? [shape]) {
    const at = (p) => `${round(p.x)} ${round(p.y)}`;
    const list = path.segments;
    out += `M${at(list[0].point)}`;
    const count = path.closed ? list.length : list.length - 1;
    for (let i = 0; i < count; i++) {
      const [from, to] = [list[i], list[(i + 1) % list.length]];
      out += from.handleOut.isZero() && to.handleIn.isZero() ? `L${at(to.point)}` : `C${at(from.point.add(from.handleOut))} ${at(to.point.add(to.handleIn))} ${at(to.point)}`;
    }
    if (path.closed) out += "Z";
  }
  return out;
}

for (const [name, drawn] of Object.entries(ICONS)) {
  const icon = enlarge(drawn);
  // The icon in pieces, which are also its moving parts. `k` says how a piece is drawn: stroke (a line), dot (filled), solid (filled and
  // stroked, so its corners stay round) or fill (a solid icon). A closed line also gets a soft tint under it.
  const pieces = [];
  if (icon.body) pieces.push(["b", icon.body, "stroke"]);
  (icon.lines ?? []).forEach((d, i) => pieces.push([`l${i}`, d, "stroke"]));
  (icon.dots ?? []).forEach(([cx, cy, r], i) => pieces.push([`d${i}`, circle(cx, cy, r), "dot"]));
  (icon.solids ?? []).forEach((d, i) => pieces.push([`s${i}`, d, "solid"]));
  const moves = motion[name] ?? {};
  const unknown = Object.keys(moves).filter((id) => !pieces.some(([p]) => p === id));
  if (unknown.length) throw new Error(`${name} has no part ${unknown.join(", ")}`);
  resolved[name] = pieces.map(([id, d, k]) => {
    const move = finalMove(moves[id], icon.place);
    checks.push([`${name}/${id}`, d, move, 1]);
    return { k, tint: k === "stroke" && d.endsWith("Z"), d: plain(d), ...move };
  });

  if (icon.solid) {
    if (!motion[`${name}-solid`]) throw new Error(`motion.mjs has no move for ${name}-solid`);
    const solidMove = finalMove(motion[`${name}-solid`], icon.place);
    checks.push([`${name}-solid`, solidPath(icon.solid), solidMove, 0]);
    resolved[`${name}-solid`] = [{ k: "fill", tint: false, d: plain(solidPath(icon.solid)), ...solidMove }];
  }
}
fs.mkdirSync("data", { recursive: true });
fs.writeFileSync("data/icons.json", JSON.stringify({ tint: TINT, width: W, icons: resolved }));

// A move must stay inside the icon's own outline: at no moment may the icon (all its parts together, line included) reach further out
// than it does at rest, beyond a small allowance. Otherwise parts poke out of the icon, overflow into their neighbours or cover other parts.
const shapes = { bump: (p) => Math.sin(Math.PI * p), wave: (p) => Math.sin(2 * Math.PI * p) * (1 - p), turn: (p) => p * p * (3 - 2 * p) };
const ALLOW = 2.7;
const byIcon = {};
for (const [label, d, m, pad] of checks) {
  const icon = label.split("/")[0];
  const points = [];
  for (const path of new paper.CompoundPath(d).children) {
    for (let i = 0; i <= 40; i++) points.push(path.getPointAt((path.length * i) / 40) ?? path.firstSegment.point);
  }
  (byIcon[icon] ??= []).push({ points, m, pad });
}
let overflowing = 0;
for (const [icon, list] of Object.entries(byIcon)) {
  const box = () => ({ lo: [99, 99], hi: [-99, -99] });
  const grow = (b, x, y, pad) => {
    b.lo = [Math.min(b.lo[0], x - pad), Math.min(b.lo[1], y - pad)];
    b.hi = [Math.max(b.hi[0], x + pad), Math.max(b.hi[1], y + pad)];
  };
  const rest = box();
  for (const { points, pad } of list) for (const { x, y } of points) grow(rest, x, y, pad);
  // An icon that turns right round (a circle, a ring of squares) sweeps its whole disc, so it only has to stay inside the picture.
  if (list.some(({ m }) => m.shape === "turn" && Math.abs(m.rotate) >= 90)) { rest.lo = [0, 0]; rest.hi = [24, 24]; }
  const worst = box();
  for (let step = 0; step <= 50; step++) {
    for (const { points, m, pad } of list) {
      const local = Math.min(1, Math.max(0, (step / 50 - m.delay) / m.span));
      const w = shapes[m.shape](local), a = (m.rotate * w * Math.PI) / 180, bs = m.bs * Math.sin(Math.PI * local);
      for (const { x: cx, y: cy } of points) {
        const [dx, dy] = [(cx - m.pivot[0]) * (1 + m.sx * w + bs), (cy - m.pivot[1]) * (1 + m.sy * w + bs)];
        grow(worst, m.pivot[0] + dx * Math.cos(a) - dy * Math.sin(a) + m.x * w, m.pivot[1] + dx * Math.sin(a) + dy * Math.cos(a) + m.y * w, pad);
      }
    }
  }
  const out = [rest.lo[0] - worst.lo[0], rest.lo[1] - worst.lo[1], worst.hi[0] - rest.hi[0], worst.hi[1] - rest.hi[1]];
  if (Math.max(...out) > ALLOW) {
    overflowing++;
    console.log(`OVER ${icon}: sticks out by left ${out[0].toFixed(1)} top ${out[1].toFixed(1)} right ${out[2].toFixed(1)} bottom ${out[3].toFixed(1)}`);
  }
}
if (overflowing) console.log(`${overflowing} icons move outside their own outline`);
console.log(`${Object.keys(ICONS).length} icons drawn`);
