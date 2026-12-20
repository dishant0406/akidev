// What the player remembers between plays: volume, speed and the language the viewer watches in. Plain functions, so they can be tested alone.

import type { Store } from "./subtitles.ts";

export const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];

const VOLUME_KEY = "akidev.volume";
const MUTED_KEY = "akidev.muted";
const SPEED_KEY = "akidev.speed";
const LANGUAGE_KEY = "akidev.language";

export interface Sound {
  volume: number;
  muted: boolean;
}

export function readSound(store?: Store): Sound {
  try {
    const source = store ?? localStorage;
    const volume = Number(source.getItem(VOLUME_KEY));
    return {
      volume: source.getItem(VOLUME_KEY) !== null && volume >= 0 && volume <= 1 ? volume : 1,
      muted: source.getItem(MUTED_KEY) === "1",
    };
  } catch {
    return { volume: 1, muted: false };
  }
}

export function writeSound(sound: Sound, store?: Store): void {
  try {
    const target = store ?? localStorage;
    target.setItem(VOLUME_KEY, String(sound.volume));
    target.setItem(MUTED_KEY, sound.muted ? "1" : "0");
  } catch {
    // Storage blocked: the sound just does not carry to the next play.
  }
}

/** The remembered speed, or normal speed when there is none or it is not one we offer. */
export function readSpeed(store?: Store): number {
  try {
    const speed = Number((store ?? localStorage).getItem(SPEED_KEY));
    return SPEEDS.includes(speed) ? speed : 1;
  } catch {
    return 1;
  }
}

export function writeSpeed(speed: number, store?: Store): void {
  try {
    (store ?? localStorage).setItem(SPEED_KEY, String(speed));
  } catch {
    // Storage blocked: the speed just does not carry to the next play.
  }
}

/** The next speed up or down the list, staying at the end. */
export function stepSpeed(speed: number, direction: 1 | -1): number {
  const index = SPEEDS.indexOf(speed);
  const at = index === -1 ? SPEEDS.indexOf(1) : index;
  return SPEEDS[Math.min(SPEEDS.length - 1, Math.max(0, at + direction))];
}

/** The language code the viewer watches in (`hi`, `pt-BR`), or null for any. */
export function readLanguage(store?: Store): string | null {
  try {
    const code = (store ?? localStorage).getItem(LANGUAGE_KEY);
    return code !== null && /^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,4})?$/.test(code) ? code : null;
  } catch {
    return null;
  }
}

export function writeLanguage(code: string | null, store?: Store): void {
  try {
    // "Any" is kept as an empty value, which reads back as no language.
    (store ?? localStorage).setItem(LANGUAGE_KEY, code ?? "");
  } catch {
    // Storage blocked: the language just does not carry to the next play.
  }
}
