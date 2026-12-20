/** @type {import('next').NextConfig} */
// What the edge may keep of a page. The pages are the same for everyone (what is personal, the
// viewer's history, is read in the browser), so Cloudflare serves them from near the visitor for
// two minutes and refreshes them in the background for the minute after. A short life because a
// deploy changes the scripts a page names, and an old page must not outlive them for long.
const pageCache = [{ key: "Cache-Control", value: "public, max-age=0, s-maxage=120, stale-while-revalidate=60" }];

// One id per build. Next uses it to tell an old page from a new one, and the service worker carries
// it, so a phone knows when a new version of the app is waiting (src/app/sw.js/route.ts). Next reads
// this file again in each of its build processes, so the first one stores the id in the environment
// for the others, which would otherwise each make a different one.
process.env.AKIDEV_BUILD_ID ??= Date.now().toString(36);
const BUILD_ID = process.env.AKIDEV_BUILD_ID;

const nextConfig = {
  reactStrictMode: true,
  // Next streams the title, the manifest link and the apple-mobile-web-app tags into the body for
  // browsers. iPhone Safari reads only the head when a site is added to the Home Screen, so it saw
  // none of them: no app name, no manifest, no translucent status bar. A pattern that matches every
  // browser puts them in the head.
  htmlLimitedBots: /.*/,
  generateBuildId: () => BUILD_ID,
  env: { NEXT_PUBLIC_BUILD_ID: BUILD_ID, NEXT_PUBLIC_SERVICE_WORKER: process.env.SERVICE_WORKER ?? "" },
  experimental: {
    // A page the router has fetched is kept for half a minute, so going back and forth between
    // two pages asks the server once, and a link that has been hovered is already there on click.
    staleTimes: { dynamic: 30, static: 180 },
  },
  // A self-contained server bundle, so the runtime image does not need the full
  // workspace tree.
  output: "standalone",
  // PostHog's own paths end in a slash, which Next would otherwise strip and redirect.
  skipTrailingSlashRedirect: true,
  // Analytics goes through this domain (see src/instrumentation-client.ts). The static files are
  // a different PostHog host from the events.
  async rewrites() {
    return [
      { source: "/ingest/static/:path*", destination: "https://us-assets.i.posthog.com/static/:path*" },
      { source: "/ingest/array/:path*", destination: "https://us-assets.i.posthog.com/array/:path*" },
      { source: "/ingest/:path*", destination: "https://us.i.posthog.com/:path*" },
    ];
  },
  async headers() {
    return [
      { source: "/", headers: pageCache },
      { source: "/:kind(anime|series|films)", headers: pageCache },
      { source: "/title/:key", headers: pageCache },
      // The worker and the manifest are read again on every launch: a copy kept anywhere (the browser, Cloudflare) would hold an old app on the phone.
      { source: "/sw.js", headers: [{ key: "Cache-Control", value: "no-cache, no-store, must-revalidate" }] },
      { source: "/manifest.webmanifest", headers: [{ key: "Cache-Control", value: "no-cache" }] },
    ];
  },
  images: {
    // Pictures come from the API, which resizes them (see src/lib/image-loader.ts). These are the
    // widths it makes, so the browser asks for the ones that exist and the edge shares them
    // between visitors.
    loader: "custom",
    loaderFile: "./src/lib/image-loader.ts",
    deviceSizes: [640, 828, 1080, 1280, 1600, 1920],
    imageSizes: [96, 176, 256, 352],
  },
};

export default nextConfig;
