// Tests for the caption choices: grouping by language and remembering the viewer's language.

import assert from "node:assert/strict";
import test from "node:test";

import { SUBTITLE_KEY, byLanguage, isSplitDisc, optionForChoice, optionLine, preferRelease, readChoice, writeChoice, IN_STEP, RATE_FIXES, DEFAULT_STYLE, retimeCues, twoPoint, fileTime, readTiming, writeTiming, readStyle, writeStyle, cueAttributes } from "../src/lib/subtitles.ts";
import type { SubtitleOption } from "../src/types/media.ts";

function option(id: string, lang: string, language: string, patch: Partial<SubtitleOption> = {}): SubtitleOption {
  return { id, provider: "OpenSubtitles", lang, language, label: `${id}.srt`, hearing_impaired: false, url: `https://x/${id}.vtt`, ...patch };
}

const LIST = [option("a", "en", "English"), option("b", "en", "English"), option("c", "fr", "French")];

test("options are grouped by language in the order the server listed them", () => {
  const groups = byLanguage(LIST);
  assert.deepEqual(groups.map((g) => [g.lang, g.language, g.options.length]), [["en", "English", 2], ["fr", "French", 1]]);
});

test("an option is described by provider and file, or the provider alone", () => {
  assert.equal(optionLine(LIST[0]), "OpenSubtitles · a.srt");
  assert.equal(optionLine(option("d", "en", "English", { label: "" })), "OpenSubtitles");
});

test("a remembered language picks its first option; off, unchosen or missing picks none", () => {
  assert.equal(optionForChoice(LIST, "en")?.id, "a");
  assert.equal(optionForChoice(LIST, "fr")?.id, "c");
  assert.equal(optionForChoice(LIST, "de"), null);
  assert.equal(optionForChoice(LIST, "off"), null);
  assert.equal(optionForChoice(LIST, null), null);
});

test("the choice is kept under one key, and a blocked store is not an error", () => {
  const data = new Map<string, string>();
  const store = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  assert.equal(readChoice(store), null);
  writeChoice("fr", store);
  assert.equal(data.get(SUBTITLE_KEY), "fr");
  assert.equal(readChoice(store), "fr");

  const blocked = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(readChoice(blocked), null);
  assert.doesNotThrow(() => writeChoice("en", blocked));
});

test("a disc of a split film is recognised and ordinary names are not", () => {
  assert.equal(isSplitDisc("The_Shawshank_Redemption_(1994).CD1.aFLDp.srt"), true);
  assert.equal(isSplitDisc("The Shawshank Redemption SBC AC3 aFLDp CD2.eng.srt"), true);
  assert.equal(isSplitDisc("movie.part 2.srt"), true);
  assert.equal(isSplitDisc("Breaking.Bad.S01E01.720p.HDTV.x264-BiA.srt"), false);
  assert.equal(isSplitDisc("Spartacus.2010.srt"), false);
});

test("the subtitles for the played release come first, split discs last, languages stay apart", () => {
  const list = [
    option("Movie.CD2", "en", "English"),
    option("Movie.DVDRip.XviD-AAA", "en", "English"),
    option("Movie.1080p.BluRay.x264-BBB", "en", "English"),
    option("x.BBB", "fr", "French"),
    option("y", "fr", "French"),
  ];
  const ranked = preferRelease(list, "Movie.2000.1080p.BluRay.x264-BBB");
  assert.deepEqual(ranked.map((o) => o.id), ["Movie.1080p.BluRay.x264-BBB", "Movie.DVDRip.XviD-AAA", "Movie.CD2", "x.BBB", "y"]);
  assert.deepEqual(preferRelease(list, null).map((o) => o.id).slice(0, 2), ["Movie.DVDRip.XviD-AAA", "Movie.1080p.BluRay.x264-BBB"]);
});

const round = (n: number) => Math.round(n * 10) / 10;
const memory = () => {
  const data = new Map<string, string>();
  return { data, store: { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) } };
};

test("retiming moves both ends, never goes below zero, and always starts from the file's own times", () => {
  const cues = [{ startTime: 1, endTime: 2 }, { startTime: 0.1, endTime: 0.5 }];
  const own = new WeakMap<object, [number, number]>();
  retimeCues(cues, own, { shift: -0.3, scale: 1 });
  assert.deepEqual(cues.map((c) => [round(c.startTime), round(c.endTime)]), [[0.7, 1.7], [0, 0.2]]);
  retimeCues(cues, own, { shift: 0.5, scale: 1 });
  assert.deepEqual(cues.map((c) => [round(c.startTime), round(c.endTime)]), [[1.5, 2.5], [0.6, 1]]);
  retimeCues(cues, own, IN_STEP);
  assert.deepEqual(cues.map((c) => [c.startTime, c.endTime]), [[1, 2], [0.1, 0.5]]);
});

test("a stretch scales every time", () => {
  const cues = [{ startTime: 100, endTime: 110 }];
  retimeCues(cues, new WeakMap(), { shift: 0, scale: 2 });
  assert.deepEqual([cues[0].startTime, cues[0].endTime], [200, 220]);
});

test("two marked points give the shift and stretch that put both in step", () => {
  // A 25 fps file on a 23.976 fps video: a line at 600 s in the file is spoken at 625.6 s.
  const scale = 25 / 23.976;
  const timing = twoPoint({ file: 600, video: 600 * scale }, { file: 3600, video: 3600 * scale });
  assert.ok(timing);
  assert.ok(Math.abs(timing.scale - scale) < 1e-9);
  assert.ok(Math.abs(timing.shift) < 1e-6);
  // With an offset as well.
  const offset = twoPoint({ file: 100, video: 102 }, { file: 1100, video: 1110 });
  assert.deepEqual(offset && [round(offset.scale * 1000) / 1000, round(offset.shift)], [1.008, 1.2]);
});

test("two points that are too close, or the same, are refused", () => {
  assert.equal(twoPoint({ file: 100, video: 100 }, { file: 130, video: 131 }), null);
  assert.equal(twoPoint({ file: 100, video: 100 }, { file: 100, video: 200 }), null);
  // Marked in the wrong order, or on the wrong lines: a stretch that is no frame-rate difference.
  assert.equal(twoPoint({ file: 1000, video: 100 }, { file: 100, video: 1000 }), null);
  assert.equal(twoPoint({ file: 100, video: 100 }, { file: 1100, video: 100 }), null);
});

test("the place in the file is found back from the video's time under the timing in use", () => {
  assert.equal(fileTime(130, { shift: 10, scale: 2 }), 60);
  assert.equal(fileTime(50, IN_STEP), 50);
});

test("the frame-rate fixes are the ratio of the two rates, in pairs that undo each other", () => {
  assert.ok(Math.abs(RATE_FIXES[0].scale * RATE_FIXES[1].scale - 1) < 1e-12);
  assert.ok(Math.abs(RATE_FIXES[2].scale * RATE_FIXES[3].scale - 1) < 1e-12);
  assert.ok(Math.abs(RATE_FIXES[0].scale - 1.0427) < 1e-4);
});

test("timing is kept for each subtitle file, and damaged or silly values are ignored", () => {
  const { data, store } = memory();
  assert.deepEqual(readTiming("a", store), IN_STEP);
  writeTiming("a", { shift: 1.5, scale: 1.04 }, store);
  assert.deepEqual(readTiming("a", store), { shift: 1.5, scale: 1.04 });
  assert.deepEqual(readTiming("b", store), IN_STEP);
  data.set("akidev.subtitle-timing.c", "not json");
  assert.deepEqual(readTiming("c", store), IN_STEP);
  data.set("akidev.subtitle-timing.d", JSON.stringify({ shift: 0, scale: 40 }));
  assert.deepEqual(readTiming("d", store), IN_STEP);
});

test("the look is kept, and only values we offer are taken back", () => {
  const { data, store } = memory();
  assert.deepEqual(readStyle(store), DEFAULT_STYLE);
  writeStyle({ size: "large", color: "yellow", background: "solid", raise: 2 }, store);
  assert.deepEqual(readStyle(store), { size: "large", color: "yellow", background: "solid", raise: 2 });
  data.set("akidev.subtitle-style", JSON.stringify({ size: "gigantic", color: "red", background: 7, raise: 9 }));
  assert.deepEqual(readStyle(store), DEFAULT_STYLE);
  data.set("akidev.subtitle-style", "{");
  assert.deepEqual(readStyle(store), DEFAULT_STYLE);
  assert.deepEqual(cueAttributes({ size: "huge", color: "yellow", background: "none", raise: 1 }), { "data-cue-size": "huge", "data-cue-color": "yellow", "data-cue-background": "none", "data-cue-raise": 1 });
});
