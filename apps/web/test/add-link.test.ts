import assert from "node:assert/strict";
import test from "node:test";

import { addressOf, appLink } from "../src/lib/add-link.ts";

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
