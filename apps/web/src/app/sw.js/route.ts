import { readFileSync } from "node:fs";
import { join } from "node:path";

// Built once, with the site. SERVICE_WORKER=off at build time makes the worker remove itself and
// its saved copies from every phone that has it: the way to take a bad worker back.
export const dynamic = "force-static";

const REMOVE_ITSELF = `
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      for (const name of await caches.keys()) await caches.delete(name);
      await self.registration.unregister();
      for (const client of await self.clients.matchAll()) client.navigate(client.url);
    })(),
  );
});`;

export function GET() {
  const script =
    process.env.NEXT_PUBLIC_SERVICE_WORKER === "off"
      ? REMOVE_ITSELF
      : readFileSync(join(process.cwd(), "worker/sw.js"), "utf8").replace("__BUILD__", process.env.NEXT_PUBLIC_BUILD_ID ?? "dev");
  return new Response(script, { headers: { "Content-Type": "text/javascript; charset=utf-8" } });
}
