// What the watch page needs to know about playing, kept free of React so it can be tested.

import { ApiError } from "./api.ts";

// The server keeps HEVC as it is, 8-bit or 10-bit, so a browser has to play both: one that decodes only
// 8-bit would play the sound with no picture.
const HEVC = ['video/mp4; codecs="hvc1.1.6.L120.90"', 'video/mp4; codecs="hvc1.2.4.L120.90"'];

let hevc: boolean | undefined;

/** Whether this browser plays HEVC, so the server can keep it as it is. Asked once; false on the server. */
export function canPlayHevc(): boolean {
  if (hevc === undefined) {
    if (typeof MediaSource === "undefined") return false;
    hevc = HEVC.every((type) => MediaSource.isTypeSupported(type));
  }
  return hevc;
}

/** What to tell a viewer the server has stopped sending video to for the day (its answer is 429). */
export const DAILY_LIMIT_MESSAGE =
  "That is today's limit for watching on the web. It resets tomorrow, and the desktop app has no limit: akidev.live/download";

/** What to tell the viewer when the play request itself failed. */
export function playErrorMessage(error: unknown): string {
  if (error instanceof ApiError && error.status === 503) return "The server is busy, try again in a moment.";
  return error instanceof Error ? error.message : "The API did not respond.";
}

/** What the player says when a version shows no picture for too long; the page moves on from it. */
export const SLOW_START_MESSAGE = "This version is taking too long to start.";

export const FORMAT_MESSAGE = "This version is in a format your device cannot play.";
export const UNLOADED_MESSAGE = "This version could not be loaded.";
const FAILED_MESSAGE = "Playback failed. The stream may have expired. Reload the episode to try again.";

/**
 * What to tell the viewer when the video element fails. Safari reports "not supported" (code 4) for a
 * refused or missing file as well as for a format it cannot decode, so the server is asked first: a
 * HEAD sends no video. A daily limit is never a reason to try another version, because the next one is
 * refused too. `unplayable` says the page may move on to the next version by itself.
 */
export async function explainFailure(src: string, code: number | undefined): Promise<{ message: string; unplayable: boolean }> {
  const status = await fetch(src, { method: "HEAD" }).then((response) => response.status, () => 0);
  if (status === 429) return { message: DAILY_LIMIT_MESSAGE, unplayable: false };
  if (code !== 4) return { message: FAILED_MESSAGE, unplayable: false };
  return { message: status >= 200 && status < 300 ? FORMAT_MESSAGE : UNLOADED_MESSAGE, unplayable: true };
}
