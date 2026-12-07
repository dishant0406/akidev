// Renders shot.html into PNG files: out/ios (1320 x 2868, 6.9 inch), out/ios63 (1206 x 2622, 6.3 inch) and out/play (1080 x 1920).
// Run: node build.mjs   (needs Playwright; it is found in a sibling project's node_modules)
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const require = createRequire("/Users/dishants/zerocarbon/.wt-chat-firecrawl/package.json");
const { chromium } = require("playwright");

const here = fileURLToPath(new URL(".", import.meta.url));
const SETS = [
  { name: "ios", w: 1320, h: 2868 },
  { name: "ios63", w: 1206, h: 2622 },
  { name: "play", w: 1080, h: 1920 },
];
const COUNT = 7;

const browser = await chromium.launch();
for (const set of SETS) {
  mkdirSync(`${here}out/${set.name}`, { recursive: true });
  const page = await browser.newPage({ viewport: { width: set.w, height: set.h }, deviceScaleFactor: 1 });
  for (let n = 0; n < COUNT; n++) {
    await page.goto(pathToFileURL(`${here}shot.html`).href + `?w=${set.w}&h=${set.h}&n=${n}`);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForFunction(() => [...document.images].every((i) => i.complete));
    await page.screenshot({ path: `${here}out/${set.name}/${String(n + 1).padStart(2, "0")}.png` });
  }
  await page.close();
}
await browser.close();
