// The mechanical rules of design/DESIGN_PLAN.md, as a test. The values live in globals.css and
// tailwind.config.ts. Components may only use their names.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import test from "node:test";

const src = new URL("../src", import.meta.url).pathname;

function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : /\.(ts|tsx)$/.test(e.name) ? [join(dir, e.name)] : [],
  );
}

// These draw the iOS manga app or the white /app page, a different product with its own look.
const OTHER_PRODUCT = ["components/add-phone.tsx", "components/phone.tsx", "components/phone-scene.ts", "app/app/page.tsx"];

function find(pattern: RegExp, skip: string[] = []) {
  const hits: string[] = [];
  for (const file of files(src)) {
    const name = relative(src, file);
    if (skip.includes(name)) continue;
    readFileSync(file, "utf8")
      .split("\n")
      .forEach((line, i) => {
        if (pattern.test(line)) hits.push(`${name}:${i + 1}: ${line.trim()}`);
      });
  }
  return hits;
}

test("no hex colours outside globals.css: use the colour tokens", () => {
  assert.deepEqual(find(/#[0-9a-fA-F]{3,8}\b/, [...OTHER_PRODUCT, "app/layout.tsx", "app/manifest.webmanifest/route.ts", "components/add-link.tsx", "components/feature-story.tsx"]), []);
});

test("no Tailwind palette colours: use ink, dim, faint, accent, danger, canvas, surface", () => {
  const palette = /\b(bg|text|border|ring|from|to|via|fill|stroke|divide|outline|shadow)-(red|blue|green|gray|slate|zinc|neutral|stone|amber|orange|yellow|purple|pink|indigo|emerald|rose|sky|teal|cyan|lime|violet|fuchsia)-\d/;
  assert.deepEqual(find(palette, OTHER_PRODUCT), []);
});

test("one radius scale (4, 8, 12, 16): no arbitrary corner radius", () => {
  assert.deepEqual(find(/\brounded(-[a-z]{1,2})?-\[/, OTHER_PRODUCT), []);
});

test("three fills for lifted surfaces: wash, wash-2, wash-3, not ink/[0.xx]", () => {
  assert.deepEqual(find(/\b(bg|border)-(ink|white)\/\[/), []);
});
