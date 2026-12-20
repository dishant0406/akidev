// Tests for the play helpers: HEVC detection and the message for a failed play request.

import assert from "node:assert/strict";
import test from "node:test";

import { ApiError } from "../src/lib/api.ts";
import { DAILY_LIMIT_MESSAGE, FORMAT_MESSAGE, UNLOADED_MESSAGE, canPlayHevc, explainFailure, playErrorMessage } from "../src/lib/play.ts";

test("a busy server is explained, not quoted", () => {
  assert.equal(playErrorMessage(new ApiError("busy", 503)), "The server is busy, try again in a moment.");
});

test("a used-up day is shown with the server's own words, which name the desktop app", () => {
  assert.equal(playErrorMessage(new ApiError(DAILY_LIMIT_MESSAGE, 429)), DAILY_LIMIT_MESSAGE);
});

test("any other failure keeps its own message", () => {
  assert.equal(playErrorMessage(new ApiError("No such title.", 404)), "No such title.");
  assert.equal(playErrorMessage(new Error("Could not reach the Akidev API.")), "Could not reach the Akidev API.");
  assert.equal(playErrorMessage("odd"), "The API did not respond.");
});

test("without MediaSource the browser is not offered HEVC, and it is asked once when there is", () => {
  assert.equal(canPlayHevc(), false);

  const asked: string[] = [];
  (globalThis as { MediaSource?: unknown }).MediaSource = {
    isTypeSupported: (type: string) => {
      asked.push(type);
      return true;
    },
  };
  assert.equal(canPlayHevc(), true);
  assert.equal(canPlayHevc(), true);
  assert.deepEqual(asked, ['video/mp4; codecs="hvc1.1.6.L120.90"', 'video/mp4; codecs="hvc1.2.4.L120.90"']);
});

test("a browser that decodes only 8-bit HEVC is not offered HEVC, because the server may send 10-bit", async () => {
  (globalThis as { MediaSource?: unknown }).MediaSource = { isTypeSupported: (type: string) => type.includes("hvc1.1.6") };
  // A query makes a second copy of the module, so the answer saved by the test above is not reused.
  const fresh = (await import(/* @vite-ignore */ "../src/lib/play.ts" + "?eight-bit-only")) as typeof import("../src/lib/play.ts");
  assert.equal(fresh.canPlayHevc(), false);
});

function answerWith(status: number | Error) {
  (globalThis as { fetch?: unknown }).fetch = async () => {
    if (status instanceof Error) throw status;
    return { status };
  };
}

test("Safari's 'not supported' is a format problem only when the server did send the file", async () => {
  answerWith(200);
  assert.deepEqual(await explainFailure("x", 4), { message: FORMAT_MESSAGE, unplayable: true });
  answerWith(206);
  assert.deepEqual(await explainFailure("x", 4), { message: FORMAT_MESSAGE, unplayable: true });
});

test("a refused or missing file is not called a codec problem, and the next version may be tried", async () => {
  for (const status of [404, 500, 502, 0]) {
    answerWith(status);
    assert.deepEqual(await explainFailure("x", 4), { message: UNLOADED_MESSAGE, unplayable: true });
  }
  answerWith(new Error("offline"));
  assert.deepEqual(await explainFailure("x", 4), { message: UNLOADED_MESSAGE, unplayable: true });
});

test("the daily limit is told as it is and never makes the page try another version", async () => {
  answerWith(429);
  assert.deepEqual(await explainFailure("x", 4), { message: DAILY_LIMIT_MESSAGE, unplayable: false });
  assert.deepEqual(await explainFailure("x", 2), { message: DAILY_LIMIT_MESSAGE, unplayable: false });
});

test("other element errors are a failed stream, not a reason to switch version", async () => {
  answerWith(200);
  const result = await explainFailure("x", 2);
  assert.equal(result.unplayable, false);
  assert.match(result.message, /Playback failed/);
});
