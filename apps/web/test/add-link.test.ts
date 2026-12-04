import assert from "node:assert/strict";
import test from "node:test";

import { addressOf, androidLink, appLink, readList } from "../src/lib/add-link.ts";

test("only an https address with no login can be added", () => {
  assert.equal(addressOf(" https://example.org/index.json "), "https://example.org/index.json");
  assert.equal(addressOf(["https://example.org/a", "https://other.test"]), "https://example.org/a");
  for (const bad of [undefined, "", "   ", "http://example.org", "javascript:alert(1)", "https://u:p@example.org", "example.org", "akimanga://add-repo"]) {
    assert.equal(addressOf(bad), null, String(bad));
  }
});

test("the app link carries the address, and the source only for a repository", () => {
  assert.equal(appLink("repository", "https://example.org/r.json?a=1&b=2", "one"), "akimanga://add-repo?url=https%3A%2F%2Fexample.org%2Fr.json%3Fa%3D1%26b%3D2&source=one");
  assert.equal(appLink("repository", "https://example.org/"), "akimanga://add-repo?url=https%3A%2F%2Fexample.org%2F");
  assert.equal(appLink("source", "https://example.org/s.json", "ignored"), "akimanga://add-source?url=https%3A%2F%2Fexample.org%2Fs.json");
});

test("a list's index gives the name, whether it is protected, and its sources", () => {
  const index = { schema: 1, name: "Akidev sources", key: "ab", sources: [{ id: "a", name: "Arena", lang: ["en"], nsfw: false }, { id: "d", name: "Dynasty", lang: ["en", "ja"], nsfw: true }, { name: "no id" }] };
  assert.deepEqual(readList(index), {
    name: "Akidev sources",
    protected: true,
    sources: [{ id: "a", name: "Arena", languages: "EN", adult: false }, { id: "d", name: "Dynasty", languages: "EN, JA", adult: true }],
  });
  assert.equal(readList({ schema: 1, name: "Open", sources: [] })?.protected, false);
  for (const bad of [null, "text", {}, { schema: 2, name: "x", sources: [] }, { schema: 1, name: "x" }]) assert.equal(readList(bad), null);
});

test("the Android link opens the app, and falls back to Google Play with an install tag", () => {
  const link = androidLink("repository", "https://example.org/a.json");
  assert.ok(link.startsWith("intent://add-repo?url=https%3A%2F%2Fexample.org%2Fa.json#Intent;scheme=akimanga;package=live.akidev.manga;"));
  const fallback = decodeURIComponent(link.split("S.browser_fallback_url=")[1].replace(";end", ""));
  const tag = new URL(fallback).searchParams.get("referrer")!;
  assert.equal(new URLSearchParams(tag).get("utm_medium"), "add_link");
  assert.equal(new URLSearchParams(tag).get("add"), "https://app.akidev.live/add?url=https%3A%2F%2Fexample.org%2Fa.json");
});
