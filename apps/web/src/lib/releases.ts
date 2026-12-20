// How the source picker words and orders a release. Plain functions over the API's `Release`,
// so they carry no React and can be tested alone.

import type { Release } from "../types/media.ts";

export function resolutionLabel(resolution: Release["resolution"]): string | null {
  if (!resolution) return null;
  return resolution >= 2160 ? "4K" : `${resolution}p`;
}

export function codecLabel(codec: Release["codec"]): string | null {
  switch (codec) {
    case "h264":
      return "H.264";
    case "hevc":
      return "HEVC";
    case "av1":
      return "AV1";
    default:
      return null;
  }
}

/** Only the notable case is named: compressed audio is what every release has, so it says nothing. */
export function audioLabel(audio: Release["audio"]): string | null {
  return audio === "lossless" ? "Lossless" : null;
}

/** "1.4 GB" or "700 MB". Decimal units, as the indexers and the file managers show them. */
export function sizeLabel(bytes: number | null): string | null {
  if (bytes === null || !Number.isFinite(bytes) || bytes <= 0) return null;
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  return `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}

export function seedersLabel(seeders: number | null): string {
  if (seeders === null || !Number.isInteger(seeders) || seeders < 0 || seeders > 0xffff_ffff) return "Seeders unknown";
  return seeders === 1 ? "1 seeder" : `${seeders} seeders`;
}

/** Provenance added by newer servers, falling back to the original source on older ones. */
export function releaseSources(release: Release): string[] {
  const sources = Array.isArray(release.sources) ? release.sources : [];
  const names = sources.filter((source): source is string => typeof source === "string")
    .map((source) => source.trim()).filter(Boolean);
  return [...new Set(names.length > 0 ? names : [release.source.trim()].filter(Boolean))];
}

/** The quiet badges under a title, in reading order, leaving out what the name did not say. */
export function releaseFacts(release: Release): string[] {
  return [
    resolutionLabel(release.resolution),
    codecLabel(release.codec),
    audioLabel(release.audio),
    sizeLabel(release.size_bytes),
    seedersLabel(release.seeders),
    release.pack ? "Season pack" : null,
  ].filter((fact): fact is string => fact !== null);
}

/** The server already puts the best first; the formats that may not decode follow, in the same order. */
export function groupReleases(releases: Release[]): { common: Release[]; other: Release[] } {
  return {
    common: releases.filter((release) => !release.uncommon),
    other: releases.filter((release) => release.uncommon),
  };
}

/**
 * Which release is playing: the one the viewer picked, or else the one whose title the play
 * request reported (it names the release by title, not by id).
 */
export function playingRelease(releases: Release[], picked: string | null, playedTitle: string | null): string | null {
  if (picked) return picked;
  if (!playedTitle) return null;
  return releases.find((release) => release.title === playedTitle)?.id ?? null;
}

const names = new Map<string, string>();
const displayNames = typeof Intl.DisplayNames === "function" ? new Intl.DisplayNames(["en"], { type: "language" }) : null;

/** "Hindi", from a code. The browser knows the names, so there is no table here. */
export function languageName(code: string): string {
  let name = names.get(code);
  if (name === undefined) {
    try {
      name = displayNames?.of(code) ?? code;
    } catch {
      name = code;
    }
    names.set(code, name);
  }
  return name;
}

/** "Hindi + English" in the order the title says them, or null when it names none. */
export function languageLine(release: Release): string | null {
  const names = (release.languages ?? []).map(languageName);
  return names.length > 0 ? names.join(" + ") : null;
}

/** The languages the list names, the one most releases name first: what a viewer can choose from. */
export function languagesFound(releases: Release[]): { code: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const release of releases) {
    for (const code of new Set(release.languages ?? [])) counts.set(code, (counts.get(code) ?? 0) + 1);
  }
  return [...counts].map(([code, count]) => ({ code, count })).sort((a, b) => b.count - a.count || a.code.localeCompare(b.code));
}

/** What a viewer reads first on a row: the language, the picture and the size, in plain words. */
export function releaseHeadline(release: Release): string {
  return [languageLine(release), resolutionLabel(release.resolution), sizeLabel(release.size_bytes)].filter((part): part is string => part !== null).join(" · ");
}

/** Past this a file is slow to start on most connections; the server holds the same line (`heavy` in play.rs). */
const LARGE_FILM = 9 * 1024 ** 3;
const LARGE_EPISODE = 3 * 1024 ** 3;
/** Fewer people than this share a release that is not already held by the debrid service. */
const FEW_SEEDERS = 5;

/** What to warn or promise about a release, in the viewer's words. */
export function releaseTags(release: Release, film: boolean): string[] {
  const large = release.size_bytes !== null && release.size_bytes > (film ? LARGE_FILM : LARGE_EPISODE);
  const few = release.cached !== true && release.seeders !== null && release.seeders < FEW_SEEDERS;
  return [
    release.cached === true ? "Starts fast" : null,
    release.dual_audio ? "Two audio tracks" : null,
    release.pack ? "Season pack" : null,
    large ? "Large file" : null,
    few ? "Few people sharing" : null,
  ].filter((tag): tag is string => tag !== null);
}

export type Order = "best" | "smallest";

/** "best" is the order the server sent; "smallest" puts the lightest first and the ones with no size last. */
export function orderReleases(releases: Release[], order: Order): Release[] {
  if (order === "best") return releases;
  const size = (release: Release) => release.size_bytes ?? Number.POSITIVE_INFINITY;
  return [...releases].sort((a, b) => (size(a) === size(b) ? 0 : size(a) < size(b) ? -1 : 1));
}

/** The releases that name a language, and the rest, each in the order they came. */
export function splitByLanguage(releases: Release[], code: string): { named: Release[]; rest: Release[] } {
  const names = (release: Release) => release.languages?.includes(code) === true;
  return { named: releases.filter(names), rest: releases.filter((release) => !names(release)) };
}
