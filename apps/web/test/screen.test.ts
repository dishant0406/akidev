import assert from "node:assert/strict";
import test from "node:test";

import { keepScreenOn } from "../src/lib/screen.ts";

function stub(request: () => Promise<{ release: () => void } | undefined>) {
  const listeners = new Set<() => void>();
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { wakeLock: { request } } });
  Object.defineProperty(globalThis, "document", {
    configurable: true,
    value: {
      visibilityState: "visible",
      addEventListener: (_: string, listener: () => void) => listeners.add(listener),
      removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
    },
  });
  return listeners;
}

test("the screen lock is let go when the film stops", async () => {
  let released = 0;
  const listeners = stub(async () => ({ release: () => void released++ }));
  const stop = keepScreenOn();
  await new Promise((resolve) => setImmediate(resolve));
  stop();
  assert.equal(released, 1);
  assert.equal(listeners.size, 0);
});

test("a lock that arrives after the film stopped is let go at once", async () => {
  let released = 0;
  stub(async () => ({ release: () => void released++ }));
  keepScreenOn()();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(released, 1);
});

test("a browser with no wake lock, or one that refuses, does no harm", async () => {
  stub(async () => {
    throw new Error("refused");
  });
  const stop = keepScreenOn();
  await new Promise((resolve) => setImmediate(resolve));
  stop();
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: {} });
  keepScreenOn()();
});
