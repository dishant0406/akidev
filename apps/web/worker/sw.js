// The service worker of the installed app. It is served as /sw.js by src/app/sw.js/route.ts, which
// puts the build id in place of the word below. A new build means a new file, and so a new worker.
//
// It does three things, and nothing else:
//  1. Keeps the built script, style and font files, and the logo (they never change under their name), so they are not asked for twice.
//  2. Keeps the last copy of the pages. The home page opens from that copy at once and is renewed behind it.
//     Every other page asks the network first and uses its copy only when the network is slow or gone.
//  3. Shows the site's own /offline page when there is no copy and no network. It is saved, with the
//     files it needs, when the worker installs, so it has the site's fonts, colours and layout.
// Everything else goes straight to the network, untouched: the video, the API, the pictures, the
// analytics, and any request that is not a plain GET.
const BUILD = "__BUILD__";
const FILES = `files-${BUILD}`;
const PAGES = `pages-${BUILD}`;
const OFFLINE = `offline-${BUILD}`;
const WAIT_FOR_NETWORK = 3000;
const MOST_PAGES = 40;
// Files that never change under their name.
const FILE_PATH = /^\/(_next\/static\/|icon\.svg$)/;
// Pages that are not kept: what they show is made for one viewer or one moment.
const NOT_KEPT = /^\/(watch|search|add|add-source)(\/|$)/;

// Saves /offline and everything it names (styles, scripts, fonts), so it can be drawn with no network.
// If this fails the worker does not install, and is tried again on the next visit.
self.addEventListener("install", (event) => {
  event.waitUntil(
    (async () => {
      const response = await fetch("/offline");
      if (!response.ok) throw new Error("The offline page did not load");
      const html = await response.clone().text();
      const files = await caches.open(FILES);
      const names = new Set(["/icon.svg", ...(html.match(/\/_next\/static\/[^"'\s)\\]+/g) ?? [])]);
      // One file that fails to load is not a reason to have no offline page: the page then uses the browser's font or plain styles.
      await Promise.all([...names].map((name) => files.add(name).catch(() => {})));
      await (await caches.open(OFFLINE)).put("/offline", response);
    })(),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      // The files and pages of an older build go with it: its pages name files this build does not keep.
      for (const name of await caches.keys()) if (![FILES, PAGES, OFFLINE].includes(name)) await caches.delete(name);
      // The network request for a page starts while this worker is still starting.
      await self.registration.navigationPreload?.enable();
    })(),
  );
});

// The page asks for this when the viewer taps "Reload" on the update message.
self.addEventListener("message", (event) => {
  if (event.data === "update") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== location.origin || request.headers.has("range")) return;

  if (FILE_PATH.test(url.pathname)) event.respondWith(file(request));
  else if (request.mode === "navigate") event.respondWith(url.pathname === "/" ? homePage(event) : page(event));
});

async function file(request) {
  const cache = await caches.open(FILES);
  const kept = await cache.match(request);
  if (kept) return kept;
  const response = await fetch(request);
  if (response.ok) await cache.put(request, response.clone());
  return response;
}

// The home page: the copy now, the new one for the next time.
async function homePage(event) {
  const cache = await caches.open(PAGES);
  const kept = await cache.match("/", { ignoreSearch: true });
  const fresh = fromNetwork(event);
  if (!kept) return fresh.catch(offline);
  event.waitUntil(fresh.catch(() => {}));
  return kept;
}

// Any other page: the network, unless it is slow or gone and there is a copy.
async function page(event) {
  const cache = await caches.open(PAGES);
  const kept = await cache.match(event.request);
  const fresh = fromNetwork(event);
  if (!kept) return fresh.catch(offline);
  // The worker stays alive for the slow answer, so the copy is renewed even if the viewer already got the old one.
  event.waitUntil(fresh.catch(() => {}));
  const tooSlow = new Promise((resolve) => setTimeout(() => resolve(kept), WAIT_FOR_NETWORK));
  return Promise.race([fresh, tooSlow]).catch(() => kept);
}

async function fromNetwork(event) {
  const response = (await event.preloadResponse) || (await fetch(event.request));
  const { pathname } = new URL(event.request.url);
  const isPage = response.status === 200 && response.headers.get("Content-Type")?.startsWith("text/html");
  if (isPage && !NOT_KEPT.test(pathname)) event.waitUntil(keep(event.request, pathname, response.clone()));
  return response;
}

// A page is kept only if it was built together with this worker. A page of a newer build names scripts
// that this worker did not keep and the server no longer has, so a kept copy of it would crash.
async function keep(request, pathname, response) {
  const cache = await caches.open(PAGES);
  const key = pathname === "/" ? "/" : request;
  const copy = response.clone();
  if (!(await response.text()).includes(`name="build" content="${BUILD}"`)) return cache.delete(key);
  await cache.put(key, copy);
  const kept = await cache.keys();
  if (kept.length > MOST_PAGES) await cache.delete(kept[0]);
}

async function offline() {
  const saved = await (await caches.open(OFFLINE)).match("/offline");
  return new Response(saved.body, { status: 503, headers: saved.headers });
}
