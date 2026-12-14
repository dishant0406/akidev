# Analytics events

The rules for every event the apps send. The list itself is `content/analytics/events.json` (the map), and `docs/analytics-events.md` is that list written out for people (generated). To add an event: edit the map, run `python3 content/analytics/generate.py`, call the generated function. The workflow rule is in `CLAUDE.md`.

The point is to see the user journey and what people use, so we can improve the product. It is not to watch a person. So the rules below are strict. The rules apply to every app. The streaming apps (web and desktop) have their own privacy line at the end.

## Rules

- **Send only counts, kinds, on/off values and timings.** Every property has a fixed list of values (or is a small number). Nothing a person typed or chose by name.
- **Never send:** search words, typed text, titles of series or books, source or site names, source list links, file names or paths, links, comments, highlights or notes, account names, or any error message text.
- **Names:** `object_action`, snake_case, past tense. Screens and sheets are `$screen` with `$screen_name` (PostHog's own event, which feeds its journey and paths views). Web uses `$pageview`.
- **Buckets, not exact numbers,** for anything that could single a person out: `count_bucket` is one of `0`, `1`, `2-5`, `6-20`, `21+`.
- **The switch.** The wrapper drops every event when the person turns reports off (Settings, "Share usage and crash reports"). Feature flags are not events and keep working.
- **Super properties.** Every mobile event carries `app = manga`. PostHog adds the platform, OS and app version itself.

## Property types in the map

Every property in `events.json` has one of these types, so a free-text value cannot be written by mistake.

- `enum`: one value from a fixed list in `enums`. The generated function only accepts those values.
- `bool`, `int`, `number`: a plain true or false, whole number or number.
- `bucket`: a count, a time or a rank, given to the function as the real number and sent as a label from `buckets` (for example `2-5`). Use it for anything that could single a person out.
- `code`: a short id such as a language code, an app version or a title id. It must carry a `note` saying exactly what it holds. It is never text a person wrote.
- `optional: true` on any of them means the property may be left out.
- `metrics: true` on an event allows extra numeric measurements, such as playback stall counts, whose names are fixed in code.

The screens are in `screens`. A sheet is a screen too. Each screen and event lists the apps that send it in `platforms`.

## Checks

- `python3 content/analytics/generate.py --check` fails when a generated file is out of date.
- `bash content/analytics/check-events.sh` fails when app code sends an event with a string name instead of a generated function.

## Streaming apps (web and desktop)

These follow the privacy policy at `apps/web/src/app/privacy/page.tsx`, which allows: pages and screens, title ids opened or played, playback result and time to start, subtitle language, update checks, and errors. Search words are never sent, only their length. No sign-in, so no person is named. Web `track()` lives in `apps/web/src/lib/analytics.ts`; desktop `capture()` and `screen()` in `apps/desktop/src/analytics.rs`.

Existing events: web `download_clicked`, `add_sources_clicked`, `open_in_app_clicked`, `add_link_copied`, `add_app_missing`, `in_app_browser_seen`, `playback_started`, `playback_ended`, `playback_failed`, `$pageview`. Desktop `app_opened`, `app_closed`, `update_installed`, `$screen` for each route.

Gaps are added below as they are built, in the same `object_action` style.
