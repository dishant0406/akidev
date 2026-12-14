# Akidev

Web app: `apps/web`. Check with `npm test` and `npx tsc --noEmit` there. Rust: `cargo test -p akidev`.
The tests hold the design rules (colour tokens, one radius scale, three fills). Judgment calls about look
are in `design/DESIGN_PLAN.md` for people, and `design/manga.md` for the manga app.

## Analytics (every platform, every change)

Whenever you add or change a screen, a sheet, a page or an action, add its analytics event in the same change. This covers web, the desktop app (Windows and Mac), iOS, Android and the TV app. The point is to see the user journey and what people use, so we can improve the product.

- **One map, in this order.** Events live in `content/analytics/events.json`: its enums (fixed values), buckets, screens and events (name, which apps send it, and its inputs with their types). To add an event: (1) add it to that file, (2) run `python3 content/analytics/generate.py`, (3) call the generated function. Never write an event name or a property name as a string in app code.
- **The generated functions.** iOS: `Events.chapterStarted(mode: .strip, from: .series, resumed: false)` and `.analyticsScreen(.home)`. Android: `Events.chapterStarted(...)` and `TrackScreen(AnalyticsScreen.Home)`. Web: `events.titleOpened({ from: "tile", kind: "anime" })`. Desktop: `analytics_events::update_checked(UpdateResult::Current)`. Each platform has one plain send function under them (`Analytics.track`, `track`, `analytics::capture`) that only the generated files call. The generated files and `docs/analytics-events.md` are never edited by hand. `python3 content/analytics/generate.py --check` must pass.
- **Names.** `object_action` in snake_case and past tense (`chapter_finished`). Screens and sheets use PostHog's own `$screen` event with a `$screen_name` property (this is what feeds PostHog's journey views); in the map they are `screens`. Web uses `$pageview`. Reuse an existing event when the meaning is the same.
- **Privacy.** Manga and books apps (iOS, Android): send counts, kinds, on/off values and timings only. Never send search words, typed text, titles, source or site names, file names or paths, links, comments, account names or anything a person wrote. Every property is an `enum` (fixed values), `bool`, `int`, `number`, `bucket`, or a `code` with a note saying it is a short id (never text). Streaming apps (web, desktop): stay inside what `apps/web/src/app/privacy/page.tsx` lists (pages and screens, title ids opened or played, playback result and speed, subtitle language, update and error reports). Search words are never sent, only their length. If a new event needs more than the policy lists, change the policy in the same change.
- **Respect the switch.** The wrapper already stops events when the person turns reports off. Never call the PostHog SDK directly, and never read the opt-out state to work around it.
- **A new feature is not done** until its events are in the map and sent. Say in the final message which events you added.
