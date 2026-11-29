// What the site is made of. The catalogues, sorts, genres and home rows are not here: they come
// from the server (GET /v1/screens), as they do for the desktop app.
//
// There is one site. The anime and TV hostnames only redirect to it (see src/middleware.ts).

export type ContentType = "anime" | "series" | "movie";

/** The zone the site is served from. NEXT_PUBLIC_ so the middleware and the browser can read it. */
export const SITE_DOMAIN = process.env.NEXT_PUBLIC_SITE_DOMAIN || "akidev.live";

/** Where the source and the desktop releases live. */
export const REPO_URL = "https://github.com/dishant0406/akidev";


/** The landing page for the phone app (the manga, comics and books reader) has its own host, served by this same app. */
export const APP_HOST = `app.${SITE_DOMAIN}`;
export const isAppHost = (host: string | null) => host?.trim().toLowerCase() === APP_HOST;

/** The phone app in its two stores. */
export const APP_STORE_ID = "6825537136";
export const APP_STORE_URL = `https://apps.apple.com/app/akidev/id${APP_STORE_ID}`;
export const PLAY_STORE_URL = "https://play.google.com/store/apps/details?id=live.akidev.manga";

/** What the phone's system checks before it lets a link on the app host open the app (see src/app/.well-known). */
export const IOS_APP_ID = "689N5CNAYJ.live.akidev.manga";
export const ANDROID_PACKAGE = "live.akidev.manga";
/** The key Google Play signs the app with (Play Console, Setup, App signing). */
export const ANDROID_CERT_SHA256 = "EF:AF:A2:2B:F1:53:DF:DF:35:5B:97:BC:BE:B6:52:19:66:A8:ED:E6:C1:04:0F:5C:C9:65:53:1C:A4:E2:3A:E0";

/** Akidev's own signed list of manga sources (published by the manga-sources repo): what the "Add Akidev sources" button adds. */
export const SOURCES_URL = "https://sources.akidev.live/read/v1/index.json";
