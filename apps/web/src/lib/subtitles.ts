// The caption choices: grouping the API's list by language, and remembering the viewer's language.
// Plain functions, so they can be tested alone.

import type { SubtitleOption } from "../types/media.ts";

/** What the choice is kept under in the browser: a language code, or "off". */
export const SUBTITLE_KEY = "akidev.subtitles";

export interface Language {
  lang: string;
  language: string;
  options: SubtitleOption[];
}

/** One entry per language, in the order the server listed them (English first). */
export function byLanguage(subtitles: SubtitleOption[]): Language[] {
  const groups = new Map<string, Language>();
  for (const option of subtitles) {
    const group = groups.get(option.lang);
    if (group) group.options.push(option);
    else groups.set(option.lang, { lang: option.lang, language: option.language, options: [option] });
  }
  return [...groups.values()];
}

/** What to show for one option: where it came from, and what the file is called. */
export function optionLine(option: SubtitleOption): string {
  return option.label ? `${option.provider} · ${option.label}` : option.provider;
}

export type Store = Pick<Storage, "getItem" | "setItem">;

/** The remembered choice: a language code, "off", or null when the viewer has not chosen yet. */
export function readChoice(store?: Store): string | null {
  try {
    return (store ?? localStorage).getItem(SUBTITLE_KEY) || null;
  } catch {
    return null;
  }
}

export function writeChoice(choice: string, store?: Store): void {
  try {
    (store ?? localStorage).setItem(SUBTITLE_KEY, choice);
  } catch {
    // Storage blocked: the choice just does not carry to the next episode.
  }
}

/** The option to switch on for a remembered language, or null when off, unchosen or not offered here. */
export function optionForChoice(subtitles: SubtitleOption[], choice: string | null): SubtitleOption | null {
  if (!choice || choice === "off") return null;
  return subtitles.find((option) => option.lang === choice) ?? null;
}

const NOISE = new Set(["srt", "ass", "vtt", "sub", "eng", "en", "english", "the", "and", "of", "subs"]);

function words(name: string): Set<string> {
  return new Set(
    name
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter((word) => word.length > 1 && !NOISE.has(word)),
  );
}

/** Whether a file name says it is one disc or part of a film that was shared in pieces: such a file
 * starts its clock again at that disc, so against a whole film it is out by the first disc's length. */
export function isSplitDisc(name: string): boolean {
  const tokens = name.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);
  const labels = ["cd", "disc", "disk", "part", "pt"];
  return tokens.some(
    (token, index) =>
      labels.some((label) => new RegExp(`^${label}\\d$`).test(token)) ||
      (labels.includes(token) && /^\d$/.test(tokens[index + 1] ?? "")),
  );
}

/** The list with, inside each language, the files made for the release being played first (its
 * group, "bluray", "1080p" shared with the file's name) and split-disc files last. The order among
 * equals, and of the languages, stays as the server gave it. */
export function preferRelease(subtitles: SubtitleOption[], release: string | null): SubtitleOption[] {
  const wanted = words(release ?? "");
  const score = (option: SubtitleOption) => {
    let shared = 0;
    for (const word of words(option.label)) if (wanted.has(word)) shared += 1;
    return shared - (isSplitDisc(option.label) ? 100 : 0);
  };
  return byLanguage(subtitles).flatMap((group) =>
    group.options
      .map((option, index) => ({ option, index, score: score(option) }))
      .sort((a, b) => b.score - a.score || a.index - b.index)
      .map((entry) => entry.option),
  );
}

/** How a subtitle file is laid on the picture: each time becomes `time * scale + shift`. */
export interface Timing {
  shift: number;
  scale: number;
}

export const IN_STEP: Timing = { shift: 0, scale: 1 };

/** A stretch outside this is a mistake (wrong lines marked), not a frame-rate difference. */
function sensibleScale(scale: number): boolean {
  return scale > 0.5 && scale < 2;
}

/** A file timed for one frame rate shown on a video of another drifts by this ratio. */
export const RATE_FIXES = [
  { label: "25 → 23.976 fps", scale: 25 / 23.976 },
  { label: "23.976 → 25 fps", scale: 23.976 / 25 },
  { label: "24 → 23.976 fps", scale: 24 / 23.976 },
  { label: "23.976 → 24 fps", scale: 23.976 / 24 },
];

/** Two points the viewer marked as in step: where the line is in the file, and when it is spoken. */
export interface SyncPoint {
  file: number;
  video: number;
}

/** The points must be this far apart in the file, or a small error in either would stretch every line. */
export const MIN_SYNC_GAP = 60;

/** The timing that puts both points in step, or null when they are too close to tell. */
export function twoPoint(first: SyncPoint, second: SyncPoint): Timing | null {
  if (Math.abs(second.file - first.file) < MIN_SYNC_GAP) return null;
  const scale = (second.video - first.video) / (second.file - first.file);
  return sensibleScale(scale) ? { shift: first.video - first.file * scale, scale } : null;
}

/** Where a video time sits in the file under the timing now in use. */
export function fileTime(videoTime: number, timing: Timing): number {
  return (videoTime - timing.shift) / timing.scale;
}

/** Puts every cue at its own time under `timing`. `originals` remembers the times the file came with. */
export function retimeCues(cues: { startTime: number; endTime: number }[], originals: WeakMap<object, [number, number]>, timing: Timing): void {
  for (const cue of cues) {
    let own = originals.get(cue);
    if (!own) {
      own = [cue.startTime, cue.endTime];
      originals.set(cue, own);
    }
    cue.startTime = Math.max(0, own[0] * timing.scale + timing.shift);
    cue.endTime = Math.max(0, own[1] * timing.scale + timing.shift);
  }
}

/** Timing is kept for each subtitle file, as it belongs to that file and that video. */
const TIMING_KEY = "akidev.subtitle-timing.";

export function readTiming(id: string, store?: Store): Timing {
  try {
    const saved = JSON.parse((store ?? localStorage).getItem(TIMING_KEY + id) ?? "null");
    if (Number.isFinite(saved?.shift) && Number.isFinite(saved?.scale) && sensibleScale(saved.scale)) return { shift: saved.shift, scale: saved.scale };
  } catch {
    // Storage blocked or damaged: start in step.
  }
  return IN_STEP;
}

export function writeTiming(id: string, timing: Timing, store?: Store): void {
  try {
    (store ?? localStorage).setItem(TIMING_KEY + id, JSON.stringify(timing));
  } catch {
    // Storage blocked: the timing just does not carry to the next play.
  }
}

/** What the viewer can change about how the words look. */
export interface CueStyle {
  size: "small" | "medium" | "large" | "huge";
  color: "white" | "yellow";
  background: "none" | "soft" | "solid";
  raise: 0 | 1 | 2;
}

export const DEFAULT_STYLE: CueStyle = { size: "medium", color: "white", background: "soft", raise: 0 };

const STYLE_KEY = "akidev.subtitle-style";
export const SIZES: CueStyle["size"][] = ["small", "medium", "large", "huge"];
export const COLORS: CueStyle["color"][] = ["white", "yellow"];
export const BACKGROUNDS: CueStyle["background"][] = ["none", "soft", "solid"];
export const RAISES: CueStyle["raise"][] = [0, 1, 2];

/** The attributes the player's frame carries, which globals.css turns into the look of `video::cue`. */
export function cueAttributes(style: CueStyle) {
  return { "data-cue-size": style.size, "data-cue-color": style.color, "data-cue-background": style.background, "data-cue-raise": style.raise };
}

export function readStyle(store?: Store): CueStyle {
  try {
    const saved = JSON.parse((store ?? localStorage).getItem(STYLE_KEY) ?? "null");
    return {
      size: SIZES.find((value) => value === saved?.size) ?? DEFAULT_STYLE.size,
      color: COLORS.find((value) => value === saved?.color) ?? DEFAULT_STYLE.color,
      background: BACKGROUNDS.find((value) => value === saved?.background) ?? DEFAULT_STYLE.background,
      raise: RAISES.find((value) => value === saved?.raise) ?? DEFAULT_STYLE.raise,
    };
  } catch {
    return DEFAULT_STYLE;
  }
}

export function writeStyle(style: CueStyle, store?: Store): void {
  try {
    (store ?? localStorage).setItem(STYLE_KEY, JSON.stringify(style));
  } catch {
    // Storage blocked: the look just does not carry to the next play.
  }
}
