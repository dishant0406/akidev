import { analyticsReady } from "@/lib/analytics";

// The project token is public by design (it only lets events in), and Next inlines it at build
// time. Without one, PostHog never starts.
const token = process.env.NEXT_PUBLIC_POSTHOG_TOKEN;

let lastCountedPath = "";

// PostHog is loaded once the page has finished loading and the browser is idle, so the script is not part of what the first
// screen waits for. The first page view is counted when it starts, as it was.
async function start(token: string) {
  const { default: posthog } = await import("posthog-js");
  posthog.init(token, {
    // Events go to our own domain and are forwarded by the rewrites in next.config.mjs, so a
    // blocker list that knows posthog.com does not hide them, and the visitor's browser talks
    // to one host only.
    api_host: "/ingest",
    ui_host: "https://us.posthog.com",
    defaults: "2026-05-30",
    // Visitors are anonymous and stay that way: there is nothing to sign in to.
    person_profiles: "identified_only",
    // localStorage, not a cookie: the privacy policy promises Akidev sets none.
    persistence: "localStorage",
    // Pages are counted as the router moves between them.
    capture_pageview: "history_change",
    // The router also rewrites the address without leaving the page, which counted the same page
    // again (one session showed "/" seven times in a row). A page view is dropped when its path is
    // the one already counted.
    before_send: (event) => {
      // The Instagram and Facebook browser throws "Java object is gone" by itself. It is not a bug in the page.
      if (event?.event === "$exception" && JSON.stringify(event.properties).includes("Java object is gone")) return null;
      if (event?.event !== "$pageview") return event;
      if (location.pathname === lastCountedPath) return null;
      lastCountedPath = location.pathname;
      return event;
    },
    // Uncaught errors and unhandled rejections go to error tracking.
    capture_exceptions: true,
    // Only the events named in src/lib/analytics.ts callers; no click scraping, no recordings.
    autocapture: false,
    disable_session_recording: true,
    // The privacy policy says Do Not Track is honoured.
    respect_dnt: true,
  });
  analyticsReady(posthog);
}

if (token) {
  const later = () => (typeof requestIdleCallback === "function" ? requestIdleCallback(() => void start(token), { timeout: 4000 }) : setTimeout(() => void start(token), 1500));
  if (document.readyState === "complete") later();
  else window.addEventListener("load", later, { once: true });
}
