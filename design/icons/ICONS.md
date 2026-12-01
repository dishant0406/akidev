# Akidev manga icons

Our own icons for the manga apps (iOS and Android), replacing the Solar set. The look comes from the app: a bright, rounded,
geometric UI (Nunito, bold titles, radii 14 to 32), one flat colour per icon, shown at 18 to 24 pt. So the lines are medium bold with
round ends, corners are soft, and a light tint fills each shape.


## Files

- `data/icons.json` is the one file both apps read (iOS packs it as a resource, Android as an asset). Nothing is generated per platform: each
  app draws the paths itself at run time, so there are no per-icon image or drawable files. `home-solid` is the bold twin of `home`.
- `build.mjs` draws the icons (geometry lives there) and writes that file. To add an icon: add an entry to `build.mjs` and a move to
  `motion.mjs`, run `node build.mjs`, and use it as `AkiIcon("name")`.
- `preview/gallery.mjs` writes `preview/gallery.html` (ignored by git): every icon with a Play button and a scrub slider.
- TV app (`apps/tv-android`) still uses Solar through `content/manga/fetch-icons.py`. Not moved yet.

## Rules (viewBox units)

- Style: "soft duotone". Chosen by the owner on 2026-12-01 from three candidates (soft duotone, chunky bubble, pop shadow; see
  `preview/index.html`). Fun and friendly, still minimal. The old Solar look was rejected as sharp and common.
- Canvas 24 x 24, one unit is one point at 24 pt. Live area 2 to 22 on both axes, so centre lines sit between 2.5 and 21.5.
- Icons are drawn small in `build.mjs` and `enlarge` grows each by 1.3 (less if it would pass 2.5 to 21.5) and centres it. Added on
  2026-12-01 (1.15 first, then 1.3) because the first drawings looked too small beside the Solar ones, which filled the whole canvas.
- Line: weight 2, round caps, round joins. Straight on, no perspective.
- Tint: every closed shape (the body, or any line path that ends in `Z`) has a soft fill under its line, `currentColor` at
  `fill-opacity` 0.22. The tint path comes first in the file, with `stroke="none"`. Open strokes (arrows, ticks, handles) get no tint.
- Corners are big and soft: cards and keys r 3.5 to 4.5, tiles r 2.6, bars r 1.75, folders and trays r 3. Shapes bulge a little
  instead of meeting in points (play, warning, bookmark, filter, previous, next).
- Every gap between two strokes is at least 1.5 (centre distance 3.5 or more). Cut-outs in solid twins are at least 2 wide.
- Detail: at most 3 parts in one icon. Dots are filled circles r 1 to 1.7 (`fill="currentColor" stroke="none"`).
- Colour is `currentColor` only. The app colours it. The tint is the same colour, so a yellow selected icon gets a yellow tint.
- The first line-drawn path of an outline icon (after the tints) is its body, one closed outline, with no `fill` attribute, so CSS `fill`
  can fill it. Every other path sets its own `fill`.
- Solid twin (`-solid`): body filled, the outline grown by half the line weight, details cut out with a `fill-rule="evenodd"`
  compound path. No strokes, no tint. Only icons that show a selected or done state have one.
- Files hold paths only (no circle, rect, transform, mask, clip-path), because the Android converter reads paths only.

## Duotone flag

Every closed shape has a tint part. `AkiIcon` draws it or leaves it out. By default
it decides alone: tinted for a normal or muted colour at 18 pt or more, flat on yellow (`onPrimary`), over a picture (`onMedia`) and
when smaller than 18. Pass `duotone: true` or `false` to force it. Solid twins have no tint, so the flag changes nothing for them.

## Motion

Every icon has its own move, played once and never in a loop. The move belongs to what the icon is: a door opens, a lid lifts, a knob
slides, the gear turns, the plus turns a quarter. It is written in `motion.mjs`, part by part (`b` the body, `l0 l1 ...` the lines,
`d0 d1 ...` the dots), each with a pivot, a turn, a stretch, a slide, a shape over time and a delay. `node build.mjs` writes each part
to `icons.json` with its path (plain M, L, C, Z), how it is drawn (`k`: stroke, dot, solid or fill), whether it has a tint, and its move.

Rules for a move:
- It stays inside the 24 x 24 picture, including the line. `build.mjs` checks this and lists any part that goes outside.
- No generic pop. A move must say something about the object. Rest and end look the same, so a turn must land on a look-alike
  (the 4 squares turn 90, the star turns 90, swap turns 180, refresh turns 360).
- A solid twin is one piece, so its move is one move for the whole icon (`name-solid` in `motion.mjs`).

In code, `AkiIcon(name, play: n)` plays the move each time the counter `n` goes up. While it plays, the icon is drawn in its parts; at
rest it is one picture. Buttons (`AkiIconButton`, `AkiButton`) count their own presses and the tab bar plays the tab you pick.
Reduce Motion turns it off on iOS. `preview/gallery.html` (made by `node preview/gallery.mjs`) shows every icon with a Play button and
a slider to scrub the move.

## Pipeline

`build.mjs`: `paper` + `paperjs-offset` make the solid twins (`grow` the filled shapes by half the weight (1), `expand` lines
into outlines, subtract the cuts) and the gear (a disc united with eight rounded teeth). `svgpath` rotates and rounds to 2 decimals.

## Sizes

Shown at 18 pt (rows, chips), 20 to 24 pt (buttons: half of a 44 pt round button, so 22), 24 pt (tab bar). One drawing, 24 canvas,
for all sizes. Gaps were checked at 20.

## Decisions

- Solid twins exist for: book, bookmark, check, close, home, inbox, library, lock, play, server, sources, warning. Same set as
  before. `book` and `library` cut a line through the shape on purpose (spine, band).
- `library` is three books, one leaning. `zip` is an archive box. `back`, `forward`, `down` are plain chevrons, not arrows. `add`, `check`, `close` are a mark inside a ring.
- `restore` is `refresh` mirrored.
- No `<mask>`, `<clipPath>` or gradients: they break when an icon is used twice and Xcode ignores some.

## Neighbors

Render new icons next to `home`, `bookmark`, `search` and `settings`.

Not checked yet: the tint (`fill-opacity`) on a real iPhone, and the Android drawables (`fillAlpha`) on a device. Both build.
