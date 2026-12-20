// Tests for what the player remembers: volume, mute and speed.

import assert from "node:assert/strict";
import test from "node:test";

import { SPEEDS, readLanguage, readSound, readSpeed, stepSpeed, writeLanguage, writeSound, writeSpeed } from "../src/lib/player-settings.ts";

function memory() {
  const data = new Map<string, string>();
  return { data, store: { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) } };
}

test("with nothing kept the sound is full and on, and a kept sound comes back", () => {
  const { store } = memory();
  assert.deepEqual(readSound(store), { volume: 1, muted: false });
  writeSound({ volume: 0.4, muted: true }, store);
  assert.deepEqual(readSound(store), { volume: 0.4, muted: true });
});

test("a volume outside zero to one is ignored", () => {
  const { data, store } = memory();
  data.set("akidev.volume", "7");
  assert.equal(readSound(store).volume, 1);
  data.set("akidev.volume", "0");
  assert.equal(readSound(store).volume, 0);
});

test("a kept speed comes back, and one we do not offer is normal speed", () => {
  const { data, store } = memory();
  assert.equal(readSpeed(store), 1);
  writeSpeed(1.5, store);
  assert.equal(readSpeed(store), 1.5);
  data.set("akidev.speed", "3.3");
  assert.equal(readSpeed(store), 1);
});

test("the speed steps along the list and stays at the ends", () => {
  assert.equal(stepSpeed(1, 1), 1.25);
  assert.equal(stepSpeed(1, -1), 0.75);
  assert.equal(stepSpeed(2, 1), 2);
  assert.equal(stepSpeed(0.5, -1), 0.5);
  assert.equal(stepSpeed(1.1, 1), 1.25);
  assert.ok(SPEEDS.includes(1));
});

test("a blocked store is not an error", () => {
  const blocked = { getItem: () => { throw new Error("blocked"); }, setItem: () => { throw new Error("blocked"); } };
  assert.deepEqual(readSound(blocked), { volume: 1, muted: false });
  assert.equal(readSpeed(blocked), 1);
  writeSound({ volume: 1, muted: false }, blocked);
  writeSpeed(2, blocked);
});

test("a kept language comes back, any means none, and a value that is not a code is ignored", () => {
  const { data, store } = memory();
  assert.equal(readLanguage(store), null);
  writeLanguage("hi", store);
  assert.equal(readLanguage(store), "hi");
  writeLanguage("pt-BR", store);
  assert.equal(readLanguage(store), "pt-BR");
  writeLanguage(null, store);
  assert.equal(readLanguage(store), null);
  data.set("akidev.language", "hindi hindi");
  assert.equal(readLanguage(store), null);
});
