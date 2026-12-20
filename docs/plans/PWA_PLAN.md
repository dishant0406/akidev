# The web app as an installed app (PWA): research and plan

Date: 2026-12-20. Status: built the same day, not yet committed (see `docs/design.md`, "The web app can be installed, and opens from a saved copy"). The owner chose option B for the cold open (the saved home page). Built: phases 0 to 4 (manifest, icons, iOS tags, install card, worker, saved lists, native-feel CSS, wake lock, landscape lock). **Serwist was not used**: a hand-written worker (`apps/web/worker/sw.js`) does the job with no dependency, so the spike in section 5 did not happen. Not built: page transitions, haptics, push (phase 5 and later). Not verified on a real phone. The text below is the plan as written.

The owner's goal: the streaming web app (`apps/web`) can be installed on iPhone and Android straight from the browser, opens fast, and feels like an app, not like Chrome. No store submission. This plan covers the web app only. The manga phone app (`apps/manga-ios`, `apps/manga-android`) is a different product and is not touched.

## 1. The short answer

Yes, this works, and most of it is small. Today the site has **no manifest and no service worker**. It does have a good base: an app icon, a bottom tab bar on phones, a custom player, and Cloudflare in front.

The work, in the order that pays off:

1. **Make it installable** (manifest, icons, iOS tags, an install button). Small. Android shows a real install. On iPhone, iOS 26 opens any Home Screen site as an app by default, and a manifest makes the icon, name and look right.
2. **Make it open fast, and work with a bad connection.** Be clear about what a service worker can do here. The built script files are already kept by the browser (they are hashed and cached for a year), so keeping them again does not make the first draw faster. It only makes the app work offline. What decides the speed of a cold open is the **page HTML**, which the server renders for each request. Section 5, Phase 2 has three honest options for that, and the owner picks. The real risk of this phase is stale pages after a deploy.
3. **Remove the "browser" feel** (a few CSS rules that only apply when installed: no pull-to-reload bounce, safe areas, no tap flash, no text selection on controls).
4. **Make the player behave in the installed app** (landscape lock and screen-awake on Android, test fullscreen, lock screen controls and audio on iPhone).
5. **Later, only if wanted:** page transitions, haptics, push for new episodes.

What I would **not** do: wrap it with Capacitor, PWABuilder or a TWA to reach the stores (it brings back the store review you want to avoid), or adopt Ionic or Framework7 (they bring their own router, which fights Next.js).

The biggest honest limit: **iPhone gives a web app less than a native app.** There is no background sync, no install prompt (the user must use Share, then Add to Home Screen), video does not keep playing reliably when the phone locks, and Safari and the installed app do not share their saved data. Section 3 has the detail.

## 2. What the web app has today

Checked in the code on 2026-12-20:

- No `manifest`, no service worker, no `viewport-fit=cover`, no safe-area CSS, no `overscroll-behavior` on the page itself (only on some inner scroll boxes), no `100dvh` (the layout uses `min-h-screen`).
- `layout.tsx` has icons (`icon.svg`, `favicon.ico`, a 180 px `apple-touch-icon.png`) and `themeColor #0b0b0d`. There are no 192, 512, maskable or splash images.
- Every page is rendered per request (`export const dynamic = "force-dynamic"`, because the tabs come from the API). Only the home, the three catalogue pages and `/title/:key` get an edge cache (120 s, plus 60 s stale) from `next.config.mjs`. `/watch/*` and search are never cached.
- **How the pages get their data** (read in `app/page.tsx` and `app/title/[key]/page.tsx`): on a full page load the server fetches the data (`serverGet`, kept 60 s for home and 300 s for a title) and passes it to the page as `initial`, so the first paint has the content. On a client-side move between pages (the `rsc` header is set, see `isClientNavigation`) the server sends nothing, and the page asks the API itself with react-query. So a cold open **waits for the server HTML**, and a move inside the app waits for the API.
- **The phone landing host.** `app.akidev.live` (`isAppHost`) is served by the same layout, in a mode with no top bar, no footer and no API calls. Its page links to `https://akidev.live/download` and the privacy pages. The footer of the main site links to it ("Phone app"). The manifest, worker and install hint must be switched off on that host (Phase 1).
- **The API already allows the site.** `api.akidev.live` answers with `access-control-allow-origin: https://akidev.live` (checked with `curl -I /health`). Pictures are drawn with plain `<img>` tags, which are not CORS requests, so a worker would see them as opaque.
- Data comes from `api.akidev.live` (another origin), through react-query 3.39 (`staleTime` 5 minutes, no saving to disk). Pictures go through a custom loader to the API, which resizes them.
- The video comes from `stream.` (a host that is **not** behind Cloudflare, see `caddy/Caddyfile`) or from `/s/<token>` on the API. These are long range requests.
- The phone layout already has a fixed bottom tab bar (`topbar.tsx`), and its own Back button logic. The player has Media Session, picture in picture, fullscreen (with the iPhone special case), and speed (this session).
- Stack facts that limit choices: React 18.3.1 (not 19), Next 15.5, `output: "standalone"`, react-query 3 (its persist plugins exist in the package, marked experimental: `persistQueryClient-experimental`, `createAsyncStoragePersistor-experimental`). No dependency needs to be added to persist the cache.
- What the playing flow stores in the browser: where you stopped, subtitle choices, speed, volume and the saved language, all in `localStorage`. This matters in section 3 (storage is separate for an installed iPhone app).

## 3. What the platforms allow

### iPhone and iPad

| Topic | What I found | How sure |
|---|---|---|
| Install | Only by hand: Share, then Add to Home Screen. No install prompt exists. The Next.js guide says the same and shows a hand-made hint. | High (Next.js guide) |
| iOS 26 default | Any site added to the Home Screen opens as a web app, unless the user turns off "Open as Web App". A manifest is no longer needed, but is still read. Safari has no install requirements now. | High (WebKit blog for Safari 26.0, heise) |
| Splash screen | Still comes only from `apple-touch-startup-image`, one image per device size, plus the `apple-mobile-web-app-capable` tag. The manifest `background_color` is weak on iOS. A WebKit bug from April 2026 reports a white flash after the splash on iOS 26. | Medium (community notes, one open bug) |
| Storage | The 7-day deletion rule does not apply to Home Screen web apps. Sources disagree on a "50 MB cache limit": one calls it folklore. Ask for persistent storage anyway (`navigator.storage.persist()`). | Medium (WebKit tracking page, conflicting blogs) |
| Separate storage | The installed app has its own cookies, `localStorage` and IndexedDB, not shared with Safari. The service worker registration and Cache Storage are said to be shared. **For us: a viewer who used the site in Safari starts with an empty "continue watching" and no saved language in the installed app.** | Medium (one source), needs a test on a real phone |
| Push | Works only for the installed app, only after a tap, no silent push. Declarative Web Push and the badge number are in iOS 18.4 and later. Not available in a Safari tab. | High (WebKit blog) |
| Background sync, share target | Not supported. | Medium |
| Haptics | `navigator.vibrate` does not exist on iPhone. A trick with a hidden `<input type=checkbox switch>` gives a tap feel on iOS 17.4 and later. One library says it stopped working in 26.5. It may break at any time. | Low to medium |
| Video and audio in the background | Media Session gives lock screen controls. Background playback from an installed web app is inconsistent and version dependent. Audio can lose its lock screen controls after 30 seconds of pause (an Apple forum thread). Wake Lock did not work inside Home Screen apps in the reports I found. | Low (old and community reports): **must test on a real phone** |
| hls.js | iPhone uses Managed Media Source from iOS 17.1, or the native player. The player already works on iPhone (tested earlier in the simulator, including the fullscreen path). | Medium |
| EU | Apple said it would remove Home Screen web apps in the EU in 17.4, then reversed on 1 March 2024. I found nothing newer. | Medium |

### Android

| Topic | What I found |
|---|---|
| Install | Chrome shows its install prompt when: HTTPS, a manifest with `name` or `short_name`, 192 px and 512 px icons, `start_url`, `display` standalone (or fullscreen, minimal-ui), and the user has clicked once and spent 30 seconds on the page. **No service worker is required by the criteria on that page.** Screenshots and a description make the install sheet richer (up to 5 screenshots). (web.dev) |
| What it installs | A WebAPK in Chrome (with Google services) and in Samsung Internet on Samsung phones. Other browsers make a plain shortcut. |
| Our own button | `beforeinstallprompt` works on Chrome and gives us a button of our own. Not on Safari. |
| Extra manifest features | `shortcuts` (long press the icon: "Continue watching"), `share_target`, `launch_handler`, `display_override`, `id`. Marked experimental or Chrome only. Use `id` and `shortcuts`, skip the rest for now. |
| Orientation and screen awake | `screen.orientation.lock("landscape")` works on Android in fullscreen, not on iPhone. Wake Lock works on Android Chrome. The player has neither today (checked: no `wakeLock` or `orientation` in `player.tsx`). |

### What a store wrapper would change

Wrapping the site with a TWA, PWABuilder or Capacitor puts it back in review by Apple or Google. You said that is the risk you want to avoid. I did not find a source in this research for the exact store rules about torrent apps, so I take your word on that, and recommend no wrapper.

One thing to check: the manga app is live in both stores under your developer account. Keep the streaming web app and its install flow out of those store apps (no link, no mention). I looked at the two generated copy files of the iOS and Android apps. They only mention `sources.akidev.live`. That is not a full check.

## 4. What "feels like an app" is made of

Ranked by how much the viewer notices, from the research and from the build notes of other projects:

1. **It opens at once.** The first picture is not a white page and a wait. This is the app files kept on the phone (service worker) and the last lists drawn from the phone, not from the network (saved query cache).
2. **No browser parts.** No address bar (standalone), no pull-to-reload, no rubber band on the whole page, no blue tap flash, no text selection on buttons, no double-tap zoom, notch and home bar respected.
3. **Moves like an app.** A tab bar that stays, transitions between pages, a Back that does what the viewer expects, scroll position kept.
4. **The player behaves.** Fullscreen, landscape, screen stays on, lock screen controls.
5. **It stays up to date** without the viewer doing anything, and never shows a broken page after a deploy.
6. **Extras:** haptics, push, badges, shortcuts.

## 5. Plan

Each phase ends with something the owner can test on a phone. Analytics: new events go in `content/analytics/events.json` as the project rules say, and the privacy page changes in the same change if more than it lists is sent.

### Phase 0: measure the start (small)

- Run Lighthouse (the PWA and performance parts) on the live site, mobile profile. Record: time to first content on a cold open, and on a repeat open, on a real iPhone and a real Android phone.
- Add one event to see standalone use: `app_opened` with `display_mode` (browser, standalone). Reuse the existing event style. Also `install_prompt_shown`, `install_accepted` (Android's `appinstalled`).
- Done when: we have numbers to beat, and we know how many viewers already open it "installed" (iOS 26 makes this common).

### Phase 1: installable (small, low risk)

Files: `src/app/manifest.ts` (the Next.js way), `public/` icons, `src/app/layout.tsx`, a small client component for the install button, `src/app/download/page.tsx` for the text.

- Manifest: `id`, `name`, `short_name`, `start_url` ("/"), `scope`, `display: standalone`, `theme_color` and `background_color` set to the dark canvas, icons 192 and 512 (purpose `any`) and a **maskable** 512, screenshots (phone, 2 to 5) and a description for Android's richer install sheet, `shortcuts` for "Continue watching" and "Search".
- iOS: `appleWebApp` metadata (capable, `black-translucent` status bar, title), `viewport-fit=cover`, a set of `apple-touch-startup-image` files in dark (one per device size, made from one script), the existing 180 px touch icon.
- Install button: on Android Chrome, hold `beforeinstallprompt` and show our own button. On iPhone, a small sheet that says Share, then Add to Home Screen, shown once and never again if dismissed. Hidden when already standalone. Never shown in a party. Reddit threads say people on iPhone cannot find the Share menu step, so make the sheet a picture with an arrow, not only words.
- **Keep it off the phone-app host.** The manifest link, the worker registration and the install hint must not run when `isAppHost(host)` is true (`app.akidev.live`). That host is the store app's landing page. Its page links to the streaming site's `/download` and privacy pages, and the footer of the main site links to it. A test checks that the layout in landing mode has no manifest link. Also keep the streaming app out of the store apps and their store listings (no link, no mention).
- Done when: Chrome DevTools shows the manifest with no warnings, Android shows "Install app", and an iPhone install opens full screen with the right icon and name.

### Phase 2: the service worker (medium, the risky one)

Library: **Serwist** (the successor of next-pwa, which is not kept up). Use its "configurator" mode (Serwist 9.4 and later): `next build && serwist build`. It runs after Next builds, so it can see the built files. I did not find a statement that Serwist supports `output: "standalone"` or Next 15.5, so **the first task is a spike**: build it, and check the worker lists the hashed `_next/static` files.

**The decision first: what makes a cold open fast?** A cold open waits for the page HTML (the server fetches the data, then sends the page). The hashed script files are already kept by the browser for a year. So a worker that only keeps files adds offline use, not speed. There are three options. The owner chooses (question 1 in section 9):

- **Option A: network first** for pages (the plan below). Safest. Gain: the app works offline and on a bad connection. A cold open is as fast as today (the edge cache already helps for 2 minutes).
- **Option B: stale while revalidate for the home page HTML** (`start_url`). The phone shows the last copy at once and updates behind it. Gain: a real instant open. Cost: a stale page names old script files after a deploy, so it needs the build id guard and the update bar below, and a stale home page can show an old "continue watching" until the refresh lands. Needs a spike and a test on real phones.
- **Option C: a small precached shell page** that draws from saved data in the browser (Phase 3). Gain: instant and works offline. Cost: the largest change, and it works against how the pages are built now (server renders `initial`). Showing saved data in the first render is the same hydration-mismatch problem we fixed in the player this session: the saved data must be read after the page has mounted, never during the first render.

I recommend: ship Option A first (Phase 2), measure in Phase 0 and again after, then decide on B with the real numbers. Do not start with C.

Rules for the worker (this is where mistakes hurt):

- **Never touch**: `/v1/play`, `/v1/*` writes, `POST`, `/s/*`, the `stream.` host, any request with a `Range` header, `/ingest/*` (analytics), party WebSocket traffic. The worker must not answer video at all.
- **Precache**: the `_next/static` files (hashed, safe), the icons, the offline page, fonts. Reason: offline use, not speed.
- **Pages (navigations)**: network first with a short timeout (about 3 s), then the last good copy, then the offline page. Not "cache first": the pages are server-rendered and a stale page names old script files. The saved copy is only for a bad connection.
- **Pictures** from the API: they are drawn by plain `<img>` tags, so a worker sees them as opaque responses, and browsers count an opaque response as a large amount of quota. First check the image response headers (`curl -I` on a resized picture): if they already carry a long `Cache-Control`, the browser's own cache covers this and the worker needs no picture cache at all. Add one only if that check shows a gap, and then only with a small limit.
- **Catalogue data**: **one cache only.** Phase 3 saves the react-query cache on the phone. The worker does not cache `/v1/*` JSON a second time. Never cache `/v1/play` (the video link is a token and expires).
- **Cloudflare**: `sw.js` and the manifest must not be cached long, anywhere. Set `Cache-Control: no-cache` and the right `Content-Type` on `/sw.js` in `next.config.mjs`, and check with `curl -I` that `cf-cache-status` is not HIT with a long age. Do **not** copy the Next.js guide's `Content-Security-Policy: default-src 'self'` onto `/sw.js` without testing: the worker's own requests go to the API host and the picture host, and a strict policy on the worker file can block them. The existing edge cache for pages stays as it is.
- **Updates**: the new worker takes over when the viewer is not in the middle of a film. Show a small "Update ready, Reload" bar when a new version is waiting, and never reload during playback. A `ChunkLoadError` handler in the error boundary reloads once and then shows the bar. Pin the Next build id across containers if more than one container serves the site.
- **Kill switch**: ship a worker version that can be turned off (an unregister path), because a bad worker is hard to remove from phones. Test the unregister before the first release.

Done when: with the phone in airplane mode the installed app opens, shows the last pages it saw, and a clear "you are offline" page for what it cannot show. After a deploy, an installed phone gets the new version in at most a few minutes with no broken page. A film still plays and seeks (range requests are untouched).

### Phase 3: instant data (small to medium)

- Save the react-query cache to IndexedDB with the plugins already in react-query 3.39 (`persistQueryClient-experimental`). **Save only**: screens, home rows, catalogue pages, title details, the episode list. **Never save** the play result (`PLAY`), releases lists, search results or anything with a token. `maxAge` 24 hours, and a `buster` equal to the build id, so a new deploy drops old shapes. Set the query `cacheTime` to at least `maxAge`, or restored entries are thrown away at once.
- **Where this helps, and where it does not.** It helps a move inside the app (client navigation, where the page asks the API itself), and the list rows after the page has mounted. It does **not** make a cold open faster by itself: the document still waits for the server (see the decision in Phase 2). Restore the saved data after mount, so the first client render matches the server HTML.
- Draw the saved lists at once, then refresh in the background. Skeletons only for what has never loaded.
- Ask for persistent storage once (`navigator.storage.persist()`), quietly.
- Done when: moving between pages in the installed app draws the saved lists at once, the first client render still matches the server HTML (no hydration error in the console), and a deploy that changes a data shape does not break an installed phone.

An alternative is to upgrade to TanStack Query 5, which has a stable persister. I would not do that for this goal. It is a larger change for the same result.

### Phase 4: touch and screen polish (small, low risk)

All rules below apply in the installed app, or are safe everywhere. Files: `globals.css`, `layout.tsx`.

- `@media (display-mode: standalone)`: `overscroll-behavior: none` on the page, so pull-down does not reload or bounce it. Keep `contain` on inner scroll boxes (already done). A normal browser tab keeps its own behavior.
- Safe areas: `viewport-fit=cover`, then pad the fixed bottom tab bar and the top by `env(safe-area-inset-*)`. Today the bar sits on the home indicator on a notched phone when installed.
- Height: `min-h-screen` is `100vh`. Reddit reports conflict here: some say `100dvh` leaves a gap at the bottom of an installed iPhone app (the "chin") and `100vh` or `height: 100%` fixed it, others use `viewport-fit=cover` with `env(safe-area-inset-bottom)`. Do not change it by reading. Test both on a real iPhone in the installed app, and keep what shows no gap.
- `touch-action: manipulation` (no double-tap zoom, no 300 ms wait), `-webkit-tap-highlight-color: transparent`, `user-select: none` and `-webkit-touch-callout: none` on buttons, cards and the player, not on text people copy.
- Inputs at 16 px or more so iPhone does not zoom into the search box. Hover styles only inside `@media (hover: hover)`.
- Match the html and body background to the splash colour to reduce the white flash.
- **Status bar style.** `black-translucent` lets the page draw under the status bar. Reddit threads from September 2026 report that iOS 27 blurs the top edge of installed apps with that style, and that a later Safari 27.3 reportedly fixes it. This is unverified. Test `default` and `black-translucent` on the newest iOS before choosing. Changing the style later means viewers must add the app again.
- Done when: in the installed app there is no pull-to-reload, no zoom on the search box, no flash on tap, and the tab bar clears the home bar.

### Phase 5: the player in the installed app (small to medium)

- Android: lock to landscape when entering fullscreen, unlock on exit (`screen.orientation.lock`, in a try, ignored where it fails). Keep the screen on while playing (`navigator.wakeLock.request("screen")`, released on pause, end and when the tab hides, taken again when visible). Both are new code, about 30 lines each, behind feature checks. **I did not search for these two in this research.** They are from general knowledge (orientation lock needs fullscreen on Android Chrome, wake lock works on Android Chrome). Verify on a real Android phone first.
- iPhone: test and write down what happens: lock screen with Media Session, locking the phone during a film, switching apps, picture in picture from the installed app, fullscreen. I expect some of these not to work. Wake Lock inside an installed iPhone app failed in the reports I found, but those reports are old, so check the current WebKit notes and test. Reddit has no evidence on hls.js or video in an installed iPhone app, so this is open. Do not promise them in the install text. If audio stops on lock, say it plainly in `/download`.
- Done when: an Android installed app rotates and stays awake in a film, and the iPhone results are written in `docs/design.md`.

### Phase 6: page transitions and gestures (optional, spike first)

- Cross-document view transitions work in Chrome 126 and Safari 18.2 (caniuse), but our navigation is client side (Next router), so the CSS-only way does not apply. Next.js also has an experimental view transition option, but I did not verify its version or whether it needs React 19 (this session did not read that page). We are on React 18.3.1. Check it before relying on it. A manual `document.startViewTransition` around `router.push` is possible. Spike it for the tab to title to watch path. If it takes more than a small component, drop it. A plain fade of the page content is a fine, cheap alternative.
- Speculation rules (instant prerender) are Chrome only. Safari does not support them. Next's own `<Link>` prefetch already covers the common case. Skip.
- Swipe back on iPhone, pull to refresh, bottom sheets: **check on a real phone first** what iOS gives in standalone. Libraries if needed (all optional): `motion` for animation, `@use-gesture/react` for swipe, a bottom sheet from Radix or Base UI (the `vaul` package may be unmaintained: its README is reported to carry that notice, which I could not confirm on the repo).

### Phase 7: only if the owner wants it

- Haptics: the checkbox trick on iPhone and `navigator.vibrate` on Android. Small and fragile. Use for a few moments only (add to list, long press). Library `web-haptics` or `ios-haptics`, or 20 lines of our own.
- Push for new episodes and the badge number: needs a backend (VAPID keys, subscription storage, a job), a privacy page change, and the viewer's "My list". A large separate project. Not recommended now.

## 6. Libraries

| Library | Use? | Why |
|---|---|---|
| Serwist (`@serwist/next`, `serwist`) | **Yes, after a spike** | The maintained Next.js service worker toolkit. Configurator mode precaches built pages and files. |
| Workbox | Not directly | Serwist is built on the same ideas. |
| `next-pwa`, `@ducanh2912/next-pwa` | No | Older, tied to webpack, replaced by Serwist. |
| react-query 3 persist plugins | **Yes** | Already in the installed package. No new dependency. |
| `idb-keyval` | Maybe | A tiny helper for the IndexedDB persister. Check if the plugin is enough alone. |
| `@khmyznikov/pwa-install` | No | A web component install dialog. Our own small sheet is simpler and matches the design tests. |
| `motion`, `@use-gesture/react` | Later, per need | Only for Phase 6, and only if a gesture is needed. |
| `vaul` | No | Possible maintenance problem, and we have our own side panel. |
| Ionic React, Framework7, Konsta UI | No | Each brings its own shell or router, and a full redesign. Konsta is only a kit and has no gestures. |
| Capacitor, TWA, PWABuilder | No | Back to store review. |
| `web-haptics` or `ios-haptics` | Optional | Fragile on iPhone, see Phase 7. |

## 7. Risks and what is not verified

- **Stale pages after a deploy** (the main risk). Mitigation in Phase 2: network first for pages, hashed files, a build id, a visible update bar, and a kill switch. Not yet tested here.
- **Serwist with Next 15.5 and `output: "standalone"`.** The docs I read do not say it works. It is the first thing to try.
- **Server-rendered pages cannot be precached as plain files.** The pages depend on the API at request time. The first offline open would show a cached copy of a page seen before, or the offline page. A fully offline first open of a never-seen page is not possible, and I do not recommend trying.
- **Separate storage on iPhone.** One source says the installed app does not share `localStorage` with Safari. If true, a viewer who installs loses "continue watching" and the saved language. We should say so in the install sheet, or carry them over (an export link). Test on a real phone before deciding.
- **iPhone background playback and lock screen** are the least certain. The evidence is old and mixed. Test, then promise nothing.
- **The service worker and the video host.** Video must bypass the worker. A mistake here would break seeking. There is a test for it in Phase 2.
- **Analytics and privacy.** `app_opened`, `install_*` events send a display mode and an outcome, nothing personal. The privacy page lists what the site sends, so it must change with them.
- **Evidence quality.** Many sources on iPhone limits are vendor blogs. I checked the main claims against WebKit, web.dev and the Next.js docs where I could. I did not run anything on a real iPhone in this research. Reddit and Hacker News findings are in section 8.

## 8. What developers say (Reddit and forums)

Source: about 30 Reddit threads read in full through Composio (r/PWA mostly, plus r/webdev, r/nextjs, r/iOSProgramming, r/selfhosted, r/capacitor, r/immich), dated December 2025 to December 2026. Hacker News gave nothing. Reddit rate-limited the research, and about 8 threads went unread. Some replies look written by bots. Treat the points as anecdotes, not statistics. Thread ids are in the form `r/<sub>/comments/<id>`.

What people say:

1. **iPhone install is the main problem.** Ordinary people cannot find Share, then Add to Home Screen, and the steps change between iOS versions (r/PWA `1uaxuj1`, r/webdev `1u2klur`). A "just a website" distrust shows up next to the App Store. Android has a real prompt. This supports the install sheet with a picture in Phase 1.
2. **iOS 27 blurs the top of installed apps** with the `black-translucent` status bar style (r/PWA `1w5mqj1`, `1w6dyn3`). Workarounds: style `default`, a fixed 1 px top element, or a sticky header. One thread says Safari 27.3 fixes it (title only). Unverified.
3. **The iPhone "chin" gap.** `100dvh` left a gap in installed mode and `100vh` fixed it for several people (r/PWA `1sdhsbu`). Others rely on `viewport-fit=cover` and safe-area insets. This is why Phase 4 says test, not assume.
4. **Stale pages after a deploy** hit a Next.js user (r/PWA `1raqcix`). Fixes people used: show a refresh prompt when a worker is waiting, force a full page load at the next navigation when an update waits, or drop the worker. This is the same risk the plan lists. A thread says `next-pwa` does not work with Turbopack (title only), which supports Serwist.
5. **Storage on iPhone is unpredictable.** Nobody could say when IndexedDB is wiped (r/capacitor `1u4gcqy`). Another thread says the offline shell on iPhone needed hand tuning (r/PWA `1slkdio`). This supports "treat saved data as a cache only", and the quiet `storage.persist()` request.
6. **Background audio works but is fragile on iPhone.** Use a plain `<audio>` element. Audio focus is lost after an interruption and is hard to get back (r/PWA `1spgkcn`). Nothing on video, hls.js or picture in picture.
7. **Many teams wrap the PWA in Capacitor, PWABuilder or a TWA** for the stores, for trust and iPhone push (r/PWA `1vasain`, `1ptb14t`). They also name rules on changing an app without review. This matches why we do not wrap it.
8. **Push on iPhone** needs an installed app and a tap, shows the app name in the title, and cannot show images (r/PWA `1uaxuj1`). Supports leaving push for later.
9. **Native feel**: no tap flash, limited selection, `overscroll-behavior`, a bottom tab bar (r/PWA `1qjgc6g`, `1qczjum`). Commenters objected to blocking zoom and selection everywhere. This is why Phase 4 limits the rules to buttons, cards and the player.
10. **Android:** Chrome's new bottom toolbar can stack with an app's own bottom bar (r/webdev `1yia00b`, December 2026). Our fixed bottom tab bar is exposed to this in the browser, not in the installed app. Test it on Android.
11. **"Logged out again"** was a short token lifetime on the server, not the PWA (r/selfhosted `1ya6b13`). We have no login on the site, so low risk.

What I did not find on Reddit: hls.js or video behaviour in an installed iPhone app, Jellyfin or Plex web clients as phone apps, the iPhone back swipe in an installed app, splash screen and instant-open numbers, and cookie or login loss with an API on another origin behind Cloudflare.

## 9. Questions for the owner

1. **How fast must a cold open be?** Option A (network first, offline works, same speed as today), Option B (an instant open from a saved home page, needs a spike and has a stale page risk), or Option C (a saved shell, the largest change). I recommend A first, then B if the numbers say so.
2. The installed iPhone app has its own storage. Do you want a way to carry "continue watching" over from Safari, or is starting empty fine?
3. Is offline play of downloaded films ever wanted? It is a large and risky project and I did not plan it.
4. Do you want push for new episodes later? It needs a backend job and a privacy page change.
5. Which phones do you have for testing (an iPhone on the newest iOS? an Android with Chrome or Samsung Internet)? Phase 5 needs real phones.

## 10. How to verify

- Lighthouse mobile before and after (Phase 0 and the end).
- Chrome DevTools, Application tab: manifest, service worker, offline mode, cache contents.
- Real Android phone: install, airplane mode open, deploy and update bar, a film with seek and rotate.
- Real iPhone (the newest iOS): Add to Home Screen, splash, safe areas, no pull-to-reload, lock the phone during a film, Safari-versus-installed storage.
- `curl -I https://akidev.live/sw.js` shows `no-cache` and the right type, and Cloudflare does not serve an old copy.
- `npm test`, `npx tsc --noEmit` and the design tests stay green. Add a test for the worker's "never cache" list (a plain function that says whether a request may be cached).

## Sources

- iOS 26 Home Screen web apps: [WebKit, Safari 26.0 features](https://webkit.org/blog/17333/webkit-features-in-safari-26-0/), [heise](https://heise.de/-10749652)
- iPhone limits: [firt.dev iOS PWA notes](https://firt.dev/notes/pwa-ios/), [MagicBell guide](https://www.magicbell.com/blog/pwa-ios-limitations-safari-support-complete-guide), [Synthetixis](https://synthetixis.com/writing/pwa-ios-2026), [WebKit tracking prevention](https://webkit.org/tracking-prevention/)
- Web Push and badges: [WebKit, Web Push on iOS](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados), [Declarative Web Push](https://webkit.org/?p=16535)
- Splash screens: [Apple forum](https://developer.apple.com/forums/thread/733490), [WebKit bug 311569](https://bugs.webkit.org/show_bug.cgi?id=311569)
- Haptics: [WebKit switch control](https://webkit.org/blog/15054/an-html-switch-control/), [ios-haptics](https://npmjs.com/package/ios-haptics)
- Android install: [web.dev install criteria](https://web.dev/articles/install-criteria), [web.dev manifest](https://web.dev/articles/add-manifest)
- Next.js: [PWA guide](https://nextjs.org/docs/app/guides/progressive-web-apps)
- Serwist: [getting started](https://serwist.pages.dev/docs/next/getting-started), [config](https://serwist.pages.dev/docs/next/config)
- Service worker updates: [Workbox, handling updates](https://developer.chrome.com/docs/workbox/handling-service-worker-updates)
- View transitions: [Chrome docs](https://developer.chrome.com/docs/web-platform/view-transitions/cross-document), [caniuse](https://caniuse.com/cross-document-view-transitions)
- Speculation rules: [caniuse](https://caniuse.com/wf-speculation-rules)
- Query cache saving: [TanStack v3 persistQueryClient](https://react-query-v3.tanstack.com/plugins/persistQueryClient)
- hls.js on iPhone: [Managed Media Source](https://dev.to/masonwritescode/playing-hls-through-managed-media-source-on-iphone-with-hlsjs-3cn8)
- EU web apps: [MacRumors, 1 March 2024](https://www.macrumors.com/2024/03/01/apple-walks-back-decision-to-disable-eu-web-apps/)
- Community evidence: about 30 Reddit threads, listed by id in section 8
- Media in installed apps: [Apple forum, lock screen audio](https://developer.apple.com/forums/thread/762582), [progressivewebapps.com](https://progressivewebapps.com/capabilities/media-and-system/)
