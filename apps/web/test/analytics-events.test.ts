// Every web event in content/analytics/events.json has a typed function, and no page calls `track("name")` itself.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

const map = JSON.parse(readFileSync("../../content/analytics/events.json", "utf8"));
const generated = readFileSync("src/lib/analytics-events.ts", "utf8");

const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : /\.(ts|tsx)$/.test(e.name) ? [join(dir, e.name)] : [],
  );

test("every web event in the map has a function in analytics-events.ts", () => {
  const missing = Object.entries<{ platforms: string[] }>(map.events)
    .filter(([, event]) => event.platforms.includes("web"))
    .map(([name]) => name)
    .filter((name) => !generated.includes(`track("${name}"`));
  assert.deepEqual(missing, []);
});

test("source files send events through `events`, never `track` with a string", () => {
  const direct = files("src")
    .filter((file) => !/lib[\\/]analytics[^\\/]*\.ts$/.test(file))
    .filter((file) => /\btrack\(\s*["'`]/.test(readFileSync(file, "utf8")));
  assert.deepEqual(direct, []);
});
