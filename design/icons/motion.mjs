// How each icon moves when it is played once. Each icon is moved by its own parts, in the shape of what it is: a door opens, a lid
// lifts, a knob slides. Numbers are in the icon's drawing coordinates (the grid in build.mjs, before it is enlarged).
//
// Parts are named by position: b = the body, l0 l1 ... = the open lines and extra shapes in order, d0 d1 ... = the dots, s0 s1 ... = solid
// shapes such as an arrowhead.
// A part can have: pivot [x, y] (what it turns and scales around), rotate (degrees, clockwise), sx and sy (added to a scale of 1),
// x and y (slide), shape (bump = out and back, wave = swings both ways and settles, turn = eases through a turn that looks the same
// at the end), bs (a scale that grows and shrinks back, on top of the shape), delay and span (when it starts and how long it takes, as a share of the whole move).
// `name-solid` is one piece, so it takes one move with no parts.
const bump = "bump", wave = "wave", turn = "turn";
const at = (delay, span) => ({ delay, span });

export default {
  home: { b: { pivot: [12, 20.5], rotate: 3, shape: wave }, l0: { pivot: [10, 18], sx: -0.75 } },
  library: { l0: { y: -1.5, ...at(0, 0.6) }, l1: { pivot: [16.5, 20], rotate: 12, shape: wave, ...at(0.3, 0.7) } },
  inbox: { l0: { y: 1 } },
  sources: {
    b: { pivot: [6.75, 6.75], rotate: 90, shape: turn, ...at(0, 0.55) },
    l0: { pivot: [17.25, 6.75], rotate: 90, shape: turn, ...at(0.15, 0.55) },
    l2: { pivot: [17.25, 17.25], rotate: 90, shape: turn, ...at(0.3, 0.55) },
    l1: { pivot: [6.75, 17.25], rotate: 90, shape: turn, ...at(0.45, 0.55) },
  },
  settings: { b: { pivot: [12, 12], rotate: 60, shape: turn }, l0: { pivot: [12, 12], rotate: 60, shape: turn } },
  add: { l0: { pivot: [12, 12], rotate: 90, shape: turn } },
  back: { l0: { x: -2 } },
  down: { l0: { y: 2 } },
  up: { l0: { y: -2 }, l1: { y: -2 } },
  bolt: { b: { pivot: [12, 12], rotate: 8, shape: wave } },
  star: { b: { pivot: [12, 12.9], rotate: 72, shape: turn } },
  heart: { b: { pivot: [12, 14], bs: 0.12 } },
  bell: { b: { pivot: [12, 4], rotate: 10, shape: wave }, l0: { pivot: [12, 4], rotate: 10, shape: wave } },
  globe: { l1: { pivot: [12, 12], sx: -0.5 } },
  shield: { l0: { y: -1 } },
  forward: { l0: { x: 2 } },
  refresh: { l0: { pivot: [12, 12], rotate: 360, shape: turn }, s0: { pivot: [12, 12], rotate: 360, shape: turn } },
  restore: { l0: { pivot: [12, 12], rotate: -360, shape: turn }, s0: { pivot: [12, 12], rotate: -360, shape: turn } },
  download: { l0: { y: -1.2, ...at(0, 0.5) }, l1: { y: -1.2, ...at(0, 0.5) }, b: { pivot: [12, 20], sy: -0.15, ...at(0.5, 0.5) } },
  share: { l0: { y: -1.2, ...at(0, 0.7) } },
  trash: { l0: { pivot: [12, 6.5], rotate: 7, shape: wave }, l1: { pivot: [12, 6.5], rotate: 7, shape: wave } },
  folder: { b: { pivot: [12, 19.5], sx: 0.06, sy: -0.1 } },
  "folder-add": { l0: { pivot: [12, 14], rotate: 90, shape: turn } },
  filter: { b: { pivot: [12, 12], rotate: 6, shape: wave } },
  order: { l0: { pivot: [4, 6.5], sx: -0.4, ...at(0, 0.6) }, l1: { pivot: [4, 12], sx: -0.4, ...at(0.15, 0.6) }, l2: { pivot: [4, 17.5], sx: -0.4, ...at(0.3, 0.6) } },
  // The knobs slide along their tracks, one each way.
  sliders: { d0: { x: -4.5 }, d1: { x: 4.5 } },
  search: { b: { pivot: [20, 20], rotate: 9, shape: wave }, l0: { pivot: [20, 20], rotate: 9, shape: wave } },
  bookmark: { b: { pivot: [12, 3.5], rotate: 10, shape: wave } },
  "bookmark-off": { l0: { pivot: [12, 12], rotate: 10, shape: wave } },
  check: { l0: { pivot: [10.8, 15.1], rotate: 12, shape: wave } },
  tick: { l0: { pivot: [9.5, 17.3], rotate: 10, shape: wave } },
  clock: { l0: { pivot: [12, 12], rotate: 360, shape: turn } },
  more: { d0: { y: -1.8, ...at(0, 0.6) }, d1: { y: -1.8, ...at(0.2, 0.6) }, d2: { y: -1.8, ...at(0.4, 0.6) } },
  play: { b: { x: 1.5 } },
  pause: { b: { x: 1.5 }, l0: { x: -1.5 } },
  previous: { b: { x: -2 }, l0: { x: -1, ...at(0.1, 0.9) } },
  next: { b: { x: 2 }, l0: { x: 1, ...at(0.1, 0.9) } },
  keyboard: {
    d0: { y: 1.2, ...at(0, 0.4) }, d1: { y: 1.2, ...at(0.15, 0.4) }, d2: { y: 1.2, ...at(0.3, 0.4) }, d3: { y: 1.2, ...at(0.45, 0.4) },
    l0: { y: 1.4, ...at(0.6, 0.4) },
  },
  server: {
    d0: { pivot: [7.5, 7], sx: -0.9, sy: -0.9, ...at(0, 0.5) },
    d1: { pivot: [7.5, 17], sx: -0.9, sy: -0.9, ...at(0.4, 0.5) },
  },
  sparkles: {
    b: { pivot: [10, 10.4], rotate: 90, shape: turn },
    l0: { pivot: [17.5, 16.75], rotate: -90, shape: turn, ...at(0.3, 0.7) },
  },
  // The front bubble leans in, then the one behind it answers.
  chats: { b: { pivot: [9.5, 17.5], rotate: -6, shape: wave }, l0: { pivot: [9.5, 11.5], rotate: 6, shape: wave, ...at(0.3, 0.7) } },
  list: {
    d0: { y: -1.5, ...at(0, 0.5) }, l0: { y: -1.5, ...at(0, 0.5) },
    d1: { y: -1.5, ...at(0.2, 0.5) }, l1: { y: -1.5, ...at(0.2, 0.5) },
    d2: { y: -1.5, ...at(0.4, 0.5) }, l2: { y: -1.5, ...at(0.4, 0.5) },
  },
  warning: {
    b: { pivot: [12, 19.5], rotate: 9, shape: wave }, l0: { pivot: [12, 19.5], rotate: 9, shape: wave }, d0: { pivot: [12, 19.5], rotate: 9, shape: wave },
  },
  swap: { l0: { pivot: [12, 12], rotate: 180, shape: turn } },
  close: { l0: { pivot: [12, 12], rotate: 180, shape: turn } },
  zip: { l1: { x: 1.6, shape: wave } },
  image: { l0: { x: -3.5 } },
  book: { l0: { pivot: [9.5, 8.5], sx: -0.85, ...at(0, 0.6) }, l1: { pivot: [9.5, 12], sx: -0.85, ...at(0.3, 0.6) } },
  headphones: {
    l0: { y: -1 },
    l1: { pivot: [5.5, 16.5], sx: 0.25, sy: 0.1, ...at(0, 0.5) },
    l2: { pivot: [18.5, 16.5], sx: 0.25, sy: 0.1, ...at(0.25, 0.5) },
  },
  qr: {
    b: { pivot: [6.75, 6.75], rotate: 90, shape: turn, ...at(0, 0.5) },
    l0: { pivot: [17.25, 6.75], rotate: 90, shape: turn, ...at(0.2, 0.5) },
    l1: { pivot: [6.75, 17.25], rotate: 90, shape: turn, ...at(0.4, 0.5) },
    l2: { pivot: [17.25, 17.25], rotate: 90, shape: turn, ...at(0.5, 0.5) },
  },
  lock: { l0: { pivot: [16, 10.5], rotate: 14 } },

  "home-solid": { pivot: [12, 20.5], rotate: 4, shape: wave },
  "inbox-solid": { pivot: [12, 20], sy: -0.08 },
  "library-solid": { pivot: [12, 20], rotate: 6, shape: wave },
  "sources-solid": { pivot: [12, 12], rotate: 90, bs: -0.2, shape: turn },
  "bookmark-solid": { pivot: [12, 3.5], rotate: 10, shape: wave },
  "check-solid": { pivot: [12, 12], rotate: 12, shape: wave },
  "close-solid": { pivot: [12, 12], rotate: 180, bs: -0.1, shape: turn },
  "play-solid": { x: 1.5 },
  "server-solid": { pivot: [12, 12], sx: 0.06, sy: -0.06 },
  "warning-solid": { pivot: [12, 19.5], rotate: 9, shape: wave },
  "lock-solid": { pivot: [12, 20.5], rotate: 9, shape: wave },
  "book-solid": { pivot: [12, 20], rotate: 5, shape: wave },
};
