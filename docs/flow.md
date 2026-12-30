# Flow

How data moves, which file does each step, and what the user sees when it goes wrong.

## The sources document

1. `sources.json` (in the akidev-sources repo) is built into every app and server (`core/src/sources.rs`, `EMBEDDED`). `core/build.rs` downloads it to `crates/core/sources.json` (git-ignored) when that file is missing.
2. At start, `load_saved` reads the copy saved by an earlier run. `keep_fresh` fetches a newer signed copy
   every 6 hours. A copy is used only if it is signed, has a higher `version`, and passes `validate`.
3. The desktop app then calls `plugin::load` (`app/src/main.rs`), which puts the switched-on plugins on top.
4. `sources::current()` is the document plus the plugins. Searches read that.

Edge cases:
- A downloaded document that fails any check is ignored, and the app keeps what it has. Nothing is shown.
- A refreshed document replaces the document but keeps the plugins (`adopt` puts them together again).
- A live document that predates `screens` or `image_hosts`: the built-in values are used.

## Screens (tabs, sorts, genres, home rows)

Desktop: `sources::screens()` is read by `app/src/home.rs` (rows, banner), `browse.rs` (heading, sorts, genres,
search tabs) and `app.rs` (top bar). Website: `layout.tsx` calls `getScreens()` (`lib/api-server.ts`), which asks `GET /v1/screens`
(`server/src/api.rs`, `screens`) at most once every five minutes and keeps the answer in the site server's memory
(and the last answer if a refresh fails). The layout hands it to `providers/screens.tsx`. `topbar.tsx`, `browse.tsx` and
`home-view.tsx` read it with `useScreens()`. `lib/screens.ts` has the small helpers.

Edge cases:
- The server's `/v1/screens` call fails and there is no earlier answer: the layout passes `null`. The provider asks again from the browser, so
  the top bar fills in a moment later. A catalogue page with no screens shows "Couldn't reach the catalogue".
- `/films` works, `/movie` is a 404 (the slug is not in `tabs`).
- `/[kind]` when the server cannot read screens: the page throws, and `error.tsx` shows its retry card. A 404
  would be kept by the edge for a while.
- The layout is `force-dynamic`: the API is not running during the site build, so nothing is built ahead.

## Pictures on the website

`/v1/img` (`server/src/img.rs`) fetches a poster only over https from a host in `sources::image_hosts()` (the
providers' `image_hosts`, built-in and live) or in `IMAGE_HOSTS`. Redirects must stay on those hosts. Anything
else is refused, and the site shows a broken image.

## Adding a plugin (desktop)

1. Settings, Plugins (`app/src/settings.rs`). The person pastes a link and presses Add (`add_plugin`).
2. `plugin::install_from_link` checks the link is a public https address, fetches it once with no redirects and
   a 256 KB cap, then calls `plugin::install`.
3. `install` parses and checks the plugin (`Plugin::check`: format, id, name, each definition, every address),
   writes `plugins/<id>.json`, and calls `load`.
4. `load` reads every file, puts the switched-on, valid ones to use through `sources::use_plugins`, and lists
   them. `merge` refuses a source whose id is taken.
5. Settings shows the list. Toggle renames the file to `.json.off` or back. Remove deletes it. Reload re-reads
   the folder, for a file dropped in by hand.

A plugin that brings a kind (`documentary`, shape `series`):
- `merge` registers the kind (`Kind::register`) and adds a tab, so the top bar, the browse page and the search
  tabs show it. The browse page lists from the plugin's catalogues, because a plugin kind has no built-in chain.
- Its keys follow the shape: `documentary-prov~id-s1e2`. A key with the wrong suffix for the shape is refused.
- Play goes through the same release search as a series. Only indexers whose `kinds` include it are asked.
- Removed: the tab goes. Saved titles still read, as series, and show no title page until the plugin is back.

A catalogue plugin, once switched on:
- Its `home` rows are in `sources::screens()`, so the desktop home page draws them (`app/src/home.rs`,
  `row.rs` call `providers::list_row` with the row's provider).
- Search adds its titles after the built-in ones (`providers::search`).
- A title opens by its own key: `providers::detail` sees the `~`, asks that provider alone, and rewrites the
  ids (title, related titles, episodes) so they carry the provider.
- Switched off or removed: the rows, the search results and the keys go away. A key saved in the library or
  history then shows no title until the plugin is back.

Edge cases and what the person sees:
- A plugin that names a kind it does not bring, or sets `Host`, `Content-Length` or another header that decides
  where a request goes: refused, with the reason, and no kind is kept.
- Not https, an IP address, `localhost`, a `.local` name, a port, or a login in the link: "… is not …", nothing
  is downloaded.
- The host does not answer or answers an error: the error text, in red under the field.
- The file is not JSON, or the wrong format, or breaks a rule: the reason, in red. Nothing is kept.
- The id clashes with a built-in or another plugin: "an indexer called … is already there". Nothing is kept.
  If it was an update of a working plugin, the old file is put back.
- A damaged file already in the folder: listed with its reason in red, and the other plugins still work.
- Switched off: the sources vanish from searches at once. Removed: the file is gone.
- The server and the website never load plugins.

## Publishing the sources document

1. Edit `sources.json` (start from the live document, not the repo copy: the daily tracker job publishes from
   the live one) and raise `version`.
2. `cargo test -p akidev-core` and `akidev-sources check` validate it.
3. Publishing (the old-app check, signing, upload, and the daily tracker job) is no longer in this repo: the scripts and the
   workflow were removed on 2026-11-26 and stay in git history before that date. The steps below describe what they did.
4. The script derived the schema 2 document (the same one with `"schema": 2`, or `sources-v2.json` in the akidev-sources repo), signs
   both, and uploads `/v2` first and the root second. The daily tracker job refreshes the trackers and the version of
   both, and keeps what the live schema 2 document holds that the other does not.
5. An app asks `/v2` first (`sources::refresh_from`). If that has nothing, is not signed by our key, or has a format
   it does not read, it asks the root. A document is used only if it is signed, newer and valid.
6. Publish before shipping a server or app that needs a new field (`empty_when`, `headers`). The exact steps,
   and what degrades if the order is wrong, are in `docs/plans/SKELETON_PLAN.md` ("How to publish this work").

## Playing a title on the server

1. `Player::play` joins the search for that title (one search for everyone who asks for the same episode).
2. `Player::resolve` waits for one of 4 slots, plans the releases (`Streamer::plan`), keeps only the viewer's pick
   if there is one, and orders the releases by what costs the server least.
3. `Player::try_sources` asks the sources the settings name, in order. Each is given its share of the time left
   (a third, then a half, then all, for three). A source the viewer's pick cannot use (the Archive) is skipped.
4. A source that gives a file ends the search. `Busy` ends it with "busy". Otherwise the last reason is told, or,
   when no release was found at all, the reason for that.
5. Edge cases: a name in `STREAM_SOURCES` that is not a source answers "Unknown stream source"; a file that failed
   is remembered for a while and not tried first next time; a file that played clears that note.

## Playing through a stream service (2026-11-22)

1. The viewer opens Settings, adds a plugin that brings a service (a link or a file), and types the service's key under
   Stream services, then Save key. The key goes to `Config.service_keys` and the settings file (readable only by its owner).
   Files: `app/src/settings.rs` (`services_section`, `save_key`), `core/src/config.rs`.
2. The viewer presses play. `app/src/watch.rs` makes a plan and calls `Streamer::resolve_plan` (`core/src/stream.rs`).
3. `resolve_plan` first calls `from_services_in`. For the best four releases, for each enabled service (`sources::current().services`):
   - a service that needs a key and has none is skipped;
   - `services::resolve_with` calls the module for `files` until it answers (`retry` waits, at most 5 s a time, 40 calls, inside
     20 s for all services);
   - `releases::pick_for_identity` picks the episode's file from the list;
   - the module is called for `link`, and the link is checked: https, public host, on one of the plugin's `media_hosts`.
4. The first link wins: `Resolution::Ready` with that url. `watch.rs` hands it to mpv. There are no torrent stats, so none show.
5. When no service has it, `resolve_plan` goes on to the torrent engine as before.

Edge cases and what the viewer sees:
- No key, wrong key, release not cached, service down, or a link on an unnamed host: the service gives nothing, the torrent
  engine runs, and the viewer sees no difference except a slower start. The reason is logged at debug level (`[service]`).
- The module crashes, loops or exceeds a limit (`core/src/code.rs`): the same.
- A service that keeps asking to retry: stops at the 20 s budget or after 40 calls.
- A plugin removed or switched off: its service leaves `sources::current().services` at once, and its key stays in the file.
- A module file missing or changed: the plugin shows its problem in Settings and is not used (`plugin::load`).

## Signing in to a manga source (2026-11-22)

The engine part, and the iPhone and Android screens that sit on it.

1. The app asks the engine about a source (`Source::info`). `has_sign_in` says the definition has an `auth` section, and `signed_in` says a session is held.
2. The app draws one field per `auth.fields` entry (hidden when `secret` is true) and calls `Source::sign_in` with what was typed, by field id. An empty field stops it before anything is sent: "Email is needed to sign in".
3. `sign_in` sends the `login` request to `base_url` only, with the fields as holes. It reads `login.vars` from the answer. Those values are the session, and the `user` value is what the app can show as "signed in as".
4. The engine hands every change of the session to the app's `SessionKeeper` (`save`), and asks it for the saved session when a source loads (`load`). The iPhone app keeps it in the Keychain (`SessionKeychain.swift`), the Android app in the Keystore (`SessionKeystore.kt`). The password is not kept.
5. Every request to `base_url` now carries `auth.headers` with the session filled in. A mirror gets nothing.
6. If a request gets 401 and the definition has `refresh`, `refresh_unless_done` asks the refresh request once (two refused requests at the same time refresh once), then the first request is asked again.
7. `sign_out` asks the `logout` request if there is one, then forgets the session either way.

**Edge cases and what the person sees.**
- Wrong account (the site answers 400, 401, 403, 404 or 422): "`<source>` did not accept that sign-in: is the account right?". Nothing is signed in. The password is not in the message.
- The site answers 200 but none of the session values are in the answer: "answered, but its answer holds no session".
- The refresh fails or is refused: the session is cleared, and the error says "the session ended, sign in again".
- A source with `auth` still works signed out. The headers are left off, so the free titles load.
- The sign-in cannot reach `base_url`: "could not sign in", with the network reason. It does not try a mirror.
- Command line: `akidev-manga-cli run` signs in first when `AKI_AUTH_<FIELD ID>` are set in the environment, so nothing is typed on the command line.
- Fixtures: the calls `sign_in` (with made-up `fields`) and `sign_out` test a definition with recorded answers.

**On the phone.** Sources tab, the source, then the Account row. "Sign in" opens a sheet titled "Sign in to <source>" with one labelled field per entry in `auth.fields` and the line "Sent to <host> only. Akidev keeps a session, not your password." The Sign in button stays off until every field has text. A refused sign-in shows the message under the fields and clears it as soon as a field changes. On success the sheet closes and the row shows the name the site gave and a Sign out button. Sign out tells the site (if the definition says how) and removes the session from the Keychain or Keystore. Removing the source removes its session too.

**Checked on the iPhone simulator** against `content/manga/demo-server.py` (its `paid` source): a wrong password, a right one, the name shown, a relaunch that gets the session back from the Keychain, and a premium chapter that opens after the server refuses the old token (`DEMO_EXPIRE=1`), with the refreshed session saved back.

**A locked chapter.** The chapter list shows a lock in the place of the read mark on a chapter the source flagged (`chapters.chapter.locked`), while the person is signed out. If the source gives `chapters.locked_label`, that word replaces the small line above the title. Tapping it opens the sign-in sheet (the default, `locked_action: "sign_in"`, and only when the source has a sign-in), and when sign-in works the sheet closes and the chapter opens at its place. With `locked_action: "none"` the lock is only shown and the tap opens the chapter. A date can lock a chapter only while it is ahead (`in_future`). Signed in, it opens like any chapter. If it still fails (the account does not cover it), the reader shows the site's own error. A source with no sign-in still shows the lock when it flags a chapter, and opens it as before. The library keeps the flag with the chapter (`chapter.locked`), so the mark is there offline.

**Recovery.** Sign out and sign in again.

## What a screen reader and large text do now (2026-11-22)

- A screen reader (VoiceOver on iPhone, TalkBack on Android) reads each control by its name. The name starts with the text you see. Icon-only buttons name the action ("Add bookmark"). Pictures that only decorate are skipped.
- Tabs, chips and the tab bar say which one is selected. The tab bar also says how many are unread ("Updates, 3 unread").
- Messages that appear without you touching anything are announced: sign-in errors, "Downloaded", share progress, "Added to library". This lives in `akiAnnounce` (iPhone, `App/UI`) and in live regions (Android, `design/`).
- Large text: buttons, tabs, chips and rows grow in height and wrap. They do not cut text. Long titles on a list still end in an ellipsis, and the full title stays available to the screen reader.
- Reduced motion (iPhone) and "Remove animations" (Android) turn slides and scales into plain fades or no motion.
- Errors: if a call fails, the screen shows a specific title from `describe(error, failed)` and the message from the engine under it. If the phone is offline the title is "Could not reach the site". The share flow retries only for the offline error type, not for a piece of text.

## Removing a series from history (2026-11-23)

1. You long press a card in "Continue reading" (`HomeView.swift` `continueMenu`, `HomeScreen.kt` with `DiscoverModel.continueMenu`) or a row in History (`LibraryView.swift`, `LibraryScreen.kt` with `LibraryModel.historyMenu`).
2. "Remove from history" calls `forgetHistory(source, series)`. The engine deletes that series' progress rows.
3. The app refreshes, then loads the history again. The card or row goes away. Other series stay.
4. "Mark all as read" (shelf only) marks every cached chapter as read. The series counts as finished, so it leaves the shelf but stays in History.

Edge cases: if the call fails, nothing changes and no message shows (the error is ignored, as in the other library menus). If the chapter list was never cached, "Mark all as read" marks nothing. The chapters you read in that series become unread again after a removal.

## Opening Discover now (2026-11-23)

1. The screen asks `reload(force: false)` (`HomeView.swift` on iPhone, `DiscoverModel.reload` on Android).
2. For each source and each list (popular, new releases) the app reads `Engine.fresh_listing`. If a list was kept in the last ten minutes, it is shown and no request is sent. Otherwise the older kept list (`remembered_listing`), if there is one, is shown while a request goes out.
3. Requests run four at a time (`Feed.swift`, `FeedModel.kt`). Each answer replaces its shelf as it arrives and is kept by the engine for next time.
4. Pull to refresh and "Try again" call `reload(force: true)`: every list is asked for again.

Edge cases: with an empty cache every list is asked for (the first launch). A source that fails still shows its kept list, and the error goes to `report`, as before. The cache is cleared only by the engine's own keep step, so a list never gets older than ten minutes without a request, unless the phone is offline: then the older kept list stays on screen.

## The phone app page, `app.akidev.live` (2026-11-23)

1. A visitor opens `app.akidev.live` (the footer link "Phone app", or a link we share). The middleware (`src/middleware.ts`) shows the page `/app` there, with the address unchanged. `/app` on the site redirects to the host, and any other path on the host redirects to the same path on the site. The layout leaves out the top bar, the footer and every call to the API on that host, and sets `data-landing` on the page, which turns on the bright colours (`globals.css`). The page works when the API is down.
2. The server draws all the words at once (`src/app/app/page.tsx`): the opening, the gallery, what the app opens, the privacy lines, the questions and the last block. Nothing needs JavaScript to be read.
3. `FeatureStory` (`src/components/feature-story.tsx`) is a tall block of scroll that holds one full-screen stage. The stage is the whole first screen: the opening words and the store buttons at the top, and a phone rising under them. The page first draws a flat phone, so the first picture is ready at once.
4. When the browser is idle, and only if it can run WebGL and is not asked to save data, the page loads the 3D phone (`phone-scene.ts`, with the `three` package) and fades it in over the flat one. Its canvas fills the whole stage.
5. As the visitor scrolls, the page works out where the scroll is, from 0 to 6 steps. Each step holds its pose for half its scroll, then the phone moves to the next pose. A pose is where the phone is on the stage (across and up), how it is turned and tilted, and how big it is. The opening words and buttons fade out in the first part of the first step. In the middle of each move the screen on the phone and the words change. The stage also changes colour: white, grey, the Night theme for books, and the app's yellow for read aloud.
6. Each step has a large title and a short line of text. They sit on the side opposite to the phone, or above and below it on a narrow screen, so they never meet the phone. They show while the phone rests at its pose. They go as soon as it starts to move, and come back a moment after it has arrived. There are no dots or other controls: the scroll is the only control.
7. The phone moves on springs, so it never snaps. A visitor can drag the stage sideways to turn the phone, and it turns back to its pose when let go. The stage draws frames only while it is on screen.
7b. Between two steps the phone makes one smooth move to the next pose (`update()` in `feature-story.tsx`). It is large, so each screen nearly fills the window. The screen changes at the middle of the move. The page colour (`html` and `body`) moves from one step's colour to the next in the same move. After the last step the colour fades to white in the last hold, so the tour ends on plain white.
7a. The page snaps to the steps. One wheel or trackpad gesture goes to the next step, however hard the flick, and the code ignores the events a trackpad sends after the finger lifts (`onWheel` in `feature-story.tsx`). On a touch screen and with the keyboard, CSS scroll snapping does the same (`scroll-snap-type` on the page, with a snap point at the start of each step and at the end of the last one, all with `scroll-snap-stop: always`). Snapping is on only while the stage is pinned. Above and below it the page scrolls freely, so a visitor is never pulled back as they leave the tour or come back into it. Scrolling down from the last step leaves the tour, and scrolling up from below lands on the last step.
8. `ScreenGallery` is the same screens as a plain row. It shows only for a visitor who asks for less motion.
9. A click on "App Store" or "Google Play" (`store-button.tsx`) sends `download_clicked` and opens the store page in a new tab. The addresses are in `src/constants/site.ts`. The same buttons are in the last block of the page.

Edge cases:
- No WebGL, or the data saver is on: the flat phone stays. Nothing else changes.
- No JavaScript: the text and links work. The flat phone shows the first screen.
- Reduced motion: there is no stage. The opening words and buttons show as plain text, and the plain row of screens shows below. Nothing is pinned or turns.
- A touch screen: the phone turns with a sideways swipe. Vertical swipes still scroll the page (`touch-action: pan-y`). The phone sits above the words.
- A screen reader: every step is in the page as text, in order, so all six are read.
- Store address wrong or app removed: the store shows its own page. Nothing on our side can check it.

The pictures in `apps/web/public/phone/` were made once from the launch film. The film's source was removed on 2026-11-26 and stays in git history.

## Searching, Done, and the Home icon (2026-11-24)

1. You type in the search field on Discover (`HomeView.swift` on iPhone, `HomeScreen.kt` on Android). You press the keyboard's Search key or the "Done" button in the field. Both call the same `onSubmit` (`AkiInput.swift`, `AkiInput.kt`).
2. `onSubmit` sets `submitted` and calls `reload()`. With "All sources" chosen, `GlobalSearchModel.search` starts one task per source (`GlobalSearchView.swift`, `GlobalSearchModel.kt`). Each source answers on its own and shows its row of covers when it arrives. A slow or broken source shows its own message.
3. A new search cancels the one still running. Answers from an old search are dropped (`self.term == term`).
4. With one source chosen, `BrowseModel.load` runs the search and shows one grid.
5. You tap the Home icon in the tab bar. If another tab is open, it opens Home as before.
6. If Home is already open, `AkiTabBar` calls `onReselect`. On iPhone, if `model.homeDirty` is true, `model.homeResets` goes up by one and the Home screen is made again (`AkiMangaApp.swift`). On Android, `DiscoverModel.goHome(router)` closes the pushed series, clears the text, search and filters, scrolls to the top and loads the dashboard.

Edge cases:
- Done on an empty field: it acts like pressing Search on an empty field. The dashboard lists show again.
- Done in a password or email field (sign-in forms): it only closes the keyboard.
- Home tapped on a clean dashboard: nothing happens, so nothing flickers.
- Home tapped while a series from the results is open: the series closes and the dashboard shows. This is the case that depends on `onDisappear` on iPhone. Check it on a phone after a change to the Home screen.
- People who read books: the Home tab is the Books home, which has no search. A tap on its icon does nothing.
- If a search crashes the app on a phone (the old "pure virtual function called" report): see the 2026-11-24 entry in `docs/design.md`. A Release build on a real phone is the only way to see it. The simulator does not.

## Asian drama release search (2026-11-25)

1. `Streamer::plan` reads the series detail from Cinemeta.
2. If `aliases.identity` names a provider for this kind and the detail has one title, `identity_aliases` asks that provider (TVmaze today) for the same IMDb id or TV database id. It adds at most two names. It also records whether the title is ambiguous. It copies country and language data when the primary catalog has none.
3. `series_search_terms` makes the episode forms for each known name.
4. The indexer engine asks the normal sources first. If none finds enough, it asks the two Nyaa live-action sources. Each Nyaa source asks once per title.
5. `rank_series_releases_by` applies the country filter only for an ambiguous title. The release name must have a word or tag of the language that `languages` links to that country (`languages::markers_for`). A country no language claims is not filtered. A year-bearing pack must match the series year.
6. `rank_releases_by` puts named episodes first. It then puts single-file fallbacks, season packs, and year-bearing packs for file inspection.
7. The torrent engine or debrid service reads the file list. `pick_video_file_for_release` must find the requested episode before playback starts.

Edge cases:

- TVmaze fails or answers slowly. Akidev keeps the Cinemeta title and continues the release search.
- TVmaze returns a different IMDb id and TV database id. Akidev does not use its alternate names.
- The title is ambiguous and no release has the correct country token. Akidev returns no source.
- A year-bearing pack has the wrong year. Akidev drops it before file inspection.
- A Nyaa request fails or returns no rows. The other sources continue.
- A year-bearing pack has no file for the requested episode. Playback rejects it.
- A release names a different episode or season. The existing hard filters reject it.

## Where the words come from (2026-11-25)

- The language words in release names, the country filter and the subtitle language names all read `languages` from the sources document in use (`core/src/languages.rs`). A document without it uses the built-in copy.
- When a new document is adopted, the three release patterns that hold language words are built again on the next use (`language_patterns` in `releases.rs`).
- When no release is found for a film or a series, `aliases.catalogue` says which kind's catalogue is asked for other names. A kind that is not listed asks nobody.
- The fallback search: `GET /v1/fallback/search` finds the kind with `Kind::parse`. A kind with no `prowlarr.categories` entry answers 400 "There is no fallback search for that kind." The category range comes from `sources::prowlarr()`, and results outside it are dropped.
- The deploy: `scripts/prowlarr-sync.js` reads `prowlarr.sites` from `https://sources.akidev.live/sources.json`. If the document cannot be read or has no `prowlarr` entry yet, it logs that and changes nothing. Publish the document before the deploy.

## Changing a word or a color of the phone apps (2026-11-26)

1. Edit the value in `content/manga/copy/<area>.json` (a word) or `content/manga/tokens.json` (a color, an opacity, a radius).
2. Run `python3 content/manga/generate.py`. It rewrites `Copy.swift`, `TokenValues.swift`, `AkiCopy.kt` and `AkiTokenValues.kt`.
3. Use the new key as `Copy.<Area>.<key>` in both apps. A value inside a sentence is a function: `Copy.Library.seriesCount(n)`.
4. Commit the JSON and the generated files together. `python3 content/manga/generate.py --check` fails if they differ.
5. `bash content/manga/check-copy.sh` fails when text is written directly in a screen. A deliberate exception ends its line with `// copy: ok`.
6. Both release scripts run steps 4 and 5 first and stop if one fails.
Text that comes from a source or a server, icon names, saved setting values and format patterns stay in code.


## Watching on the Android TV app (2026-11-26)

Files: `apps/tv-android/app/src/main/kotlin/live/akidev/tv/` (screens) and `crates/tv-ffi/src/lib.rs` (engine calls).

1. **Start.** `MainActivity` calls `start(filesDir)`: it loads the saved sources document and keeps it fresh. `App` loads
   the home rows with `home()` and shows `HomeScreen`. The Search button has the first focus.
2. **Browse or search.** The remote moves focus. Search uses the TV's own keyboard; Down leaves the text field (`Field` in
   `Components.kt`). A search runs when the viewer presses Search, not on every letter. The rows, the scroll position and the
   search live in `App`, so Back returns to the same place.
3. **Title.** OK on a poster opens `DetailScreen` (`detail(id)`). A film has a Play button. A series shows seasons and
   episodes. An anime with only an episode count gets generated episode ids.
4. **Play.** `PlayerScreen` shows "Finding a copy" while `find_stream(id, key)` runs: the plan (releases), `checkcached`
   on TorBox, the account entry (`createtorrent` with `add_only_if_cached`, then `mylist`), the file choice
   (`pick_for_identity`), then `requestdl`. Measured on the TV: 4 to 5 seconds. Each step writes one line to
   `adb logcat -s AkiTV` with the time.
5. **Watching.** ExoPlayer plays the link. OK pauses, Left and Right seek 10 seconds, Up or Down shows the bar for 3.5
   seconds. Back returns to the title.

**Edge cases and what the viewer sees.**
- No key saved: Play opens Settings.
- Wrong key: "Save and check" shows TorBox's message in red and does not save.
- No releases, or TorBox holds none: a state card says why, with "Try again" and "Back".
- The player fails (for example a codec the TV lacks): a state card with the error name.
- The catalogues cannot load: "The catalogues did not load" with "Try again".
- No poster, or it fails to load: the title name shows on the tile.

**Not built.** Typing the key from a phone on a page of the TV (the Android TV Remote app on a phone can type into the TV's keyboard
instead), a "Skip intro" button (no source of intro times), and a phone layout.

## The TV home screen (2026-11-26)

Files: `HomeScreen.kt` (hero, rows), `TopBar.kt` (bar, tabs), `MainActivity.kt` (tab and hero kept for Back).

1. The first poster of the first row has the first focus. The hero shows that title.
2. Left and Right move along a row. Each new poster becomes the hero (`onHero`). The backdrop and text cross-fade.
3. Up from the posters goes to the hero buttons, then to the bar. OK on a tab (`Tab`) filters the rows by kind. The shown tab
   has an amber line under it; the one the remote is on has the amber ring.
4. Hero buttons: a film's Play starts the player at once (`onPlay`; with no key saved it opens Settings). More info and a
   series' Episodes open the title page.
5. Back from a title page returns to Home with the same tab, the same scroll position of the rows (`HomeMemory`: the list state of
   every row) and the same search, because they live in `App`. The focus goes back to the card the remote was on (`HomeMemory.focused`);
   if that card is no longer there, to the first one.
6. Only that card gets the first focus, once. A row that scrolls back into view does not take the focus.
7. The hero changes 220 ms after the remote stops on a card, not on every step (`HERO_DELAY_MS`).

**Edge cases.** A tab with no rows shows "Nothing here yet." A title with no backdrop uses its poster. A title with no story
shows no story line (the request failed or the catalogue has none). Rows that fail to load are left out, as before.

**How the rows arrive (2026-11-27).** `MainActivity` asks `home_rows()` (names and kinds, from the definitions, no network) and makes
one `Load` for each row. `loadHomeRows` calls `home_row(i)` for each, 3 at a time and in order, and puts each answer in its place.
`homeRowsOf` turns that into what the screen shows: the rows from the first up to the first one with no answer yet (so a late row
never pushes the others down), a quiet skeleton row under them while more are coming, and a failed row left out. With no row
answered yet the screen shows its skeleton (hero and two rows). When every row failed it shows "The catalogues did not load" and
"Try again" (which asks for all rows again). The first row has the first focus as soon as it is on screen. With a warm disk cache
(answers up to a week old are shown at once and refreshed in the background) all rows are in within about 0.3 s.

## Playing, resuming and finishing on the TV (2026-11-26)

Files: `PlayerScreen.kt`, `TracksPanel.kt`, `History.kt`, `DetailScreen.kt`; `find_stream`, `subtitles` and `subtitle_file` in `crates/tv-ffi/src/lib.rs`.

1. **Start.** A film's Play, a title page button, an episode card or a Continue watching card opens `PlayerScreen` with the title,
   the id to play and a label ("Episode 3", none for a film). It calls `find_stream(id, key, failed)`.
2. **Which copy.** Releases that TorBox holds, in the ranking order of core, except those in `failed`. Releases with DTS or TrueHD
   sound go last: the TV has no decoder for them. `find_stream` returns the link and the release's hash.
3. **Resume.** The player starts at the position saved in `History` for this id, or at the start when none is saved or it was seen
   (past 90 %). The position is saved every 5 seconds while playing and when the player closes.
4. **Controls.** OK pauses, Left and Right seek 10 seconds, Up shows the bar. Down shows the bar, then moves onto its buttons:
   "Audio & subtitles" and (for an episode that has a next one) "Next episode". Up from the buttons goes back to the video. Back closes
   the panel first, then leaves the player.
5. **Audio and subtitles.** The panel lists the audio tracks of the file, then Off, the subtitle tracks of the file, then up to 12
   from outside (`subtitles(id)`). Picking one from outside fetches it as WebVTT (`subtitle_file`), saves it in the cache and loads
   the same video again at the same place with that subtitle. The first subtitle track in the language of the TV is picked at the start.
6. **Next.** At the end of an episode the next one starts (the list of the title's episodes decides). At the end of a film or the last
   episode the player closes. The finished episode is saved as seen, so Continue watching drops it.
7. **A copy that does not play.** The player error shows a card with "Try another copy": the failed release's hash is added to
   `failed` and `find_stream` is asked again.

**What the viewer sees when something fails.**
- No copy, or TorBox does not hold one: a card with the reason, "Try again" and "Back".
- The file fails in the player: a card with the error name, "Try another copy" and "Back".
- A subtitle cannot be loaded: a line "That subtitle could not be loaded." in the panel. Playing goes on.
- The key cannot be stored safely on this TV: Settings says so and does not save it.
- The history cannot be read (damaged): it is treated as empty.

**Continue watching.** One card for each title, the one watched last, newest first, without what was seen. A card opens the player
at the saved place. The title page's main button does the same, and for a series whose last episode was seen it offers the next one.

## What the viewer sees while things load (2026-11-26)

- **Start.** The top bar and shapes the size of the hero and two rows show at once; the rows replace the shapes without anything moving. On
  the second launch on, the rows of the last run show straight away (kept on disk) and are refreshed in the background.
- **Opening a title.** Its name, facts and picture show at once; story, button, seasons and episodes fill their slots when the page loads.
  If it fails, the main button's slot shows "Try again" and the reason.
- **Moving over the posters.** The hero changes after the remote rests for 220 ms. Its story is asked for after that, at most one every 2.1
  seconds; if it cannot be had, the slot stays empty.
- **A tab or row added to the definitions.** It appears within about 20 seconds of the new definitions being downloaded, without a new release.

## Episodes, View all and Filters on the TV (2026-11-27)

- **Opening a title.** The page asks the engine for the title (`detail`). Each episode comes with `released` and its air date. Episodes not out are dimmed with a clock and a date, and the header reads "N of M out". If the answer of an earlier visit is in memory, it shows at once.
- **Play from the title page.** The main button plays the episode last watched (or the next one after a finished episode, or the first), but only among the episodes that are out. If none is out yet, the slot says "No episode has aired yet." OK on a card that is not out does nothing. The player's Next button skips episodes that are not out.
- **Back from the player.** The title page returns with the season, the scroll of the episodes and the focus on the episode that was played. If the viewer pressed the main button instead, the focus returns to the main button. Back from the title page itself clears this memory.
- **A row on Home.** The last card is "View all". OK opens Browse for that row's catalogue, sort and genre. Back returns to the row, on the "View all" card.
- **The Filters button.** Next to the top bar, only on the first screen of Home and the catalogue tabs. From Settings press Right. OK opens Browse for the current tab (all catalogues on Home).
- **Browse.** The first page loads (a spinner, or "The list did not load" with Try again). Sort buttons and genre buttons re-load page 1 and keep the remote on the button. OK on a poster opens the title. At the end of the grid, "Show more" loads the next page (the label says "Loading" meanwhile). If that fails, the reason shows beside the button and pressing it again tries again. "Nothing matches these filters." shows for an empty list. Back returns to the same poster, in the same scroll.
- **Edge cases.** A title on two pages shows once. A filter with no titles shows the message above, and the buttons stay. An anime whose provider gives no total shows only the episodes that are out.

## Browse on the TV, as it works now (2026-11-28)

This replaces the "View all and Filters" steps of 2026-11-27 where they differ. The data side is the same (`browse` and `browse_options` in `crates/tv-ffi/src/lib.rs`). Only the screen changed (`BrowseScreen.kt`, `TopBar.kt`, `MainActivity.kt`).

**Getting there.**
1. On any first screen, the top bar has a Browse icon (a grid). `pick` in `MainActivity.kt` sees that index and pushes `Screen.Browse`. On a tab it is the list of that tab. On Home, Search or Settings it is all catalogues.
2. Or press OK on the "View all" card at the end of a row. That opens the list of the row's catalogue, with the row's order and genre already chosen. The heading is the catalogue name, not the row name.
3. The first poster has the focus.

**Changing the order.**
1. Press Up from the first row of posters. The focus goes to the bar.
2. Move Left or Right. The name of each order floats under its icon.
3. Press OK. `state.sort` changes, the highlight glides, the list loads again, and the focus stays on the icon. The words at the right change too.

**Choosing a genre.**
1. Move to the last icon of the bar (Genre) and press OK. The panel fades in over the right side and the list behind dims. The focus is on the genre that is chosen now ("All genres" the first time).
2. Up and Down move in the list. Left and Right do nothing: the remote cannot leave the panel while it is open (`focusProperties` in `GenrePanel`).
3. OK picks a genre. The panel closes, the focus goes back to the Genre icon, and the list loads again. The Genre icon gets an amber dot when a genre is chosen.
4. Back closes the panel without a change. A second Back leaves Browse.

**Show more.**
1. Go down past the last row. A line says how many titles are shown, and under it is the "Show more" button.
2. Press OK. The button reads "Loading" and stays where it is.
3. The new titles come in above the button. The focus jumps to the first new one (`jumpTo` in `BrowseScreen`), because the button itself has moved down, out of sight.
4. When there is nothing more, only the line with the count is left.

**Edge cases.**
- No title for a genre: a state card says "Nothing here" and tells you to choose another genre from the bar. The bar is still there.
- The first page fails: a state card with "Try again".
- "Show more" fails: the reason shows in red under the button, and the button still works.
- The filters fail to load: a state card, and no bar (there is nothing to put in it).
- Back from a title: same poster, same scroll, same order and genre. The genre panel is always closed after a return, because its open flag lives in the screen and not in `BrowseState`.
- In a panel (the genres here, or audio, subtitles and source in the player): the line that has the focus when the panel opens takes it once. Scrolling the list never moves the focus on its own.


## A title that is not out yet, and one that is too new (2026-11-28)

1. **The date is read.** A catalogue answers with a row. `card::media` (`crates/core/src/providers/card.rs`) reads `release_date` with the card's mapping from `sources.json`. AniList: the `date` expression over `startDate`, then the year. Cinemeta: the date part of `released`, then the year of `releaseInfo`. TVMaze: `premiered`. YTS: `year`.
2. **Is it out?** `Media::coming_soon` (`crates/core/src/model.rs`) answers with words ("Coming 27 January 2027", "Coming October 2027", "Coming 2027", "Coming soon") or nothing.
3. **The website.** The server puts the words in `coming_soon` on each card (`MediaOut` in `apps/server/src/dto.rs`). `facts()` in `apps/web/src/lib/media.ts` shows them in place of the year on tiles, the hero and the search palette. `playHref` in `apps/web/src/components/tile.tsx` sends a film that is not out to its title page. `apps/web/src/components/title-view.tsx` shows the words as a disabled button where Play would be, and leaves out the app download button and the episode list.
4. **The desktop app.** `apps/desktop/src/tile.rs` and `hero.rs` do the same for cards. `apps/desktop/src/title.rs` shows the words in a quiet box where Play would be (`coming_label`), with no Download button and no episode list.
5. **The TV.** `title_of` and `detail` in `crates/tv-ffi/src/lib.rs` fill `Title.coming_soon`, give a film no `play_id`, and mark every episode `released: false`. `DetailScreen.kt` shows a clock and the words in the main button's slot, and in the facts line.
6. **Someone plays it anyway** (an old link, a watch party, a direct call). `validate_request_at` in `crates/core/src/stream.rs` refuses before any search. The viewer sees the usual "Nothing playable yet" card with "This title is not out yet. Coming 27 January 2027."

Edge cases:

- No date and no status: the title counts as out. Nothing changes for it.
- A year only, and it is this year: out. We cannot know better.
- Status `NOT_YET_RELEASED` with only a year or a month that has started: still not out, and the words are "Coming soon".
- Status `NOT_YET_RELEASED` with a full date that has passed: out. The date wins, because a status can be a day stale.
- A date that does not read ("soon", a timestamp): not upcoming. It is ignored.
- A title that came out in the last 120 days and has no source: the search runs as normal, and the reason ends with "This title came out on 20 November 2026, so it can be too new to have a source." (`Plan::with_too_new_note`, used when nothing is listed and when what was found did not play). When providers failed to answer, the older "could not be reached" messages win, because that is the real cause.
- An app older than this change ignores `release_date` in `sources.json` and works as before.
- On the TV, a film that is not out has nothing to press on its page. Back should return to the list. This was not checked on a TV or an emulator, and the desktop screens were only compiled, not looked at.

## The home page rows and the "Top 10" rows (2026-11-28)

Basically: the sources document lists the rows, every app draws them, and a row with `"style": "ranked"` gets a big number beside each of its first ten titles.

**The path of a row.**

1. `screens.home` in the sources document lists the rows: title, kind, sort, optional genre, optional `style`. Core reads it into `HomeRow` (`crates/core/src/screens.rs`). A `style` value other than `ranked` makes core refuse the whole document, and the app keeps the one it had.
2. The server (`home` in `apps/server/src/api.rs`) asks the catalogues for each row, cuts a ranked row to ten with `RowStyle::trim`, and sends `style` only on ranked rows. The website reads it in `home-view.tsx` and gives it to `MediaRow` (`row.tsx`) as `ranked`.
3. The TV bridge (`home_row` in `crates/tv-ffi/src/lib.rs`) does the same and sets `ranked` on the row. `HomeScreen.kt` draws a ranked row with `RankedCard` and a plain row with `PosterCard`.
4. The desktop app builds a `RowSpec` with the style (`home.rs`), trims the list when it arrives (`MediaRow::fetch`) and draws `ranked_tile` (`row.rs`).

**Order on the page.** Continue watching (only when the viewer has something half watched), then the rows of the document in order. The three tabs show only the rows of their own kind, so the Anime tab starts with "Top 10 anime now".

**What the viewer sees when something is wrong.**

- A catalogue does not answer for a row: the row is left out (web, desktop and TV). On the website and the desktop app a failed row shows "Couldn't load this row" with a retry.
- A ranked row has fewer than ten titles: it shows the numbers it has, 1 to the last.
- An old app reads version 53: it ignores `style`, so it shows "Top 10 anime now" as a plain row of up to 24 titles, with no numbers. The name says "Top 10" over more than ten titles. The website is not affected, because the server cuts the row. It is the price of keeping old apps working.
- A title in a ranked row has no poster: its name shows in the poster's place, and the number stays.

**Edge cases.**

- Rank 10 has two digits. The website and the desktop app give every number the same room, so "10" is smaller than they might like. The TV gives "10" extra room.
- On the TV the "View all" card still ends a ranked row and opens the full list in the row's own order.
- Not checked: the desktop screens were compiled and unit tested, but I did not see them on a screen.

## The controls of the TV player (2026-11-28)

Files: `PlayerScreen.kt` (the screen, the keys, `Timeline`), `TracksPanel.kt` (`TracksPanel`, `EpisodesPanel`).

1. **The bar.** It shows while the video is paused, while a seek waits, while the remote is on a button, and for 3.5 seconds after any key.
2. **Left and Right.** `seekStep` moves `seekTarget` by 10 seconds. A quick run of presses moves 30 seconds, then 60. `LaunchedEffect(seekTarget)`
   waits 0.6 seconds and calls `player.seekTo` once. The time and the timeline show the target meanwhile.
3. **Down.** The first press shows the bar. The second moves the remote to Play or Pause. Up goes back to the screen.
4. **Buttons.** Play or Pause, back 10, forward 10 (these two use `seekBy`, so they join the same wait), Speed (next of 0.75, 1, 1.25, 1.5, 2).
5. **Audio, subtitles and source** opens the panel on the right as before. **Episodes** opens `EpisodesPanel` with the aired episodes
   (`rememberEpisodes`); OK on one saves the place and calls `onNext` with it. Back closes the panel and gives the focus back to the screen.
6. **Up next.** When there is a next episode and 40 seconds or less are left, a card shows its name and the seconds left. At the end the next
   episode starts, as before.

**Edge cases.**
- A film, or a series whose episode list has not loaded: no Episodes and no Next button, and no Up next card.
- A series with one episode: no Episodes button (there is nothing to pick), the Next button is absent too.
- Length not known yet: the time left shows `--:--` and a seek is not limited at the end.
- A seek past the end is cut to the end, which ends the video and goes to the next episode.
- A new copy picked in the panel keeps the speed; the place is saved and the new copy starts there.

## Adding a repository or a source from a link (2026-11-29)

Files: web `apps/web/src/app/add`, `add-source`, `.well-known`, `src/lib/add-link.ts`; engine `crates/manga/src/link.rs`, `repo.rs`; Android `AppModel.propose`, `RepoAddSheet.kt`, `SourceAddSheet.kt`; iPhone `AppModel.propose(link:)`, `RepoAddSheet.swift`, `SourceAddSheet.swift`.

1. A site puts `https://app.akidev.live/add?url=<address>` (or `/add-source`) on a page.
2. The person taps it. If the app is there and the phone has checked the site (`/.well-known/apple-app-site-association`, `/.well-known/assetlinks.json`), the app opens at once. Otherwise the web page shows.
3. The page has "Open in Akidev" (`akimanga://…`), the two store buttons, and the address with "Copy address", for adding it by hand.
4. The app gets the link in `MainActivity.opened` (Android) or `.onOpenURL` (iPhone). Both call `propose`, which calls `readLink`.
5. A repository link opens `RepoAddSheet`. It loads the list and shows its name, the host it comes from, protected or not, and the sources. With `&source=` and that source not installed, the button reads "Add and install <name>" and does both.
6. A source link opens `SourceAddSheet`, loads the file from the address, checks it and shows it. The person taps Install source.

Edge cases:

- **No address, or not https** (page): "This link has no address". The app link is not shown.
- **App not installed**: the page shows the store buttons. The custom link does nothing, so the page never promises it works.
- **iPhone does not open the app from a typed or pasted link**: the system opens Safari. The page's "Open in Akidev" button covers it. After the first deploy, iPhone can take up to a day to learn the file.
- **Address is not a repository**: the sheet says "This link does not lead to a source list. Check the link and try again.", with Try again. A signature that does not match, or a different key than before, is refused with its own message.
- **Source file cannot be read**: the sheet shows the error with Try again.
- **Named source is missing, installed, needs a newer app, or is adult on iPhone**: the sheet is the plain "Add repository".
- **The app is still on the first-run screen**: the sheet waits under it and shows when it is done.
- **Install fails after the repository was added**: the sheet shows the error. The repository stays, and the source can be installed from its page.

## How to measure speed on the apps (2026-12-04)

Basically: put a time mark in the app, run a cold start many times, and compare the middle value. Never trust one run, because the same build can differ by 30 percent between runs.

Android (release build with the baseline profile, emulator or phone):
1. Build and install: `./gradlew :app:assembleRelease`, then `adb install -r app/build/outputs/apk/release/app-release.apk`.
2. Compile the way Play does: `adb shell cmd package compile -m speed-profile -f live.akidev.manga`.
3. Cold start: `adb shell am force-stop live.akidev.manga`, then `adb shell am start -W -n live.akidev.manga/.MainActivity`. Do it 9 times and take the middle `TotalTime`.
4. Scroll: `adb shell dumpsys gfxinfo live.akidev.manga reset`, swipe with `adb shell input swipe`, then read `dumpsys gfxinfo`. On an emulator this only shows the GPU. To see the app's own cost, record a Perfetto trace and read the `Choreographer#doFrame` slices. If most of the time is `postAndWait`, the app is waiting for the GPU.

iOS (Release build, simulator):
1. Build the `AkiMangaApp` scheme with `-configuration Release` (the `AkiManga` scheme only builds a library).
2. Put `NSLog` marks with the time since process start in the code you care about. Remove them afterwards.
3. Launch with `xcrun simctl launch`, read the marks with `xcrun simctl spawn booted log stream`, and repeat at least five times. Drop the first run.
4. For a profile: `xcrun xctrace record --template 'Time Profiler' --device <udid> --launch live.akidev.manga --time-limit 4s`, then `xcrun xctrace export` the `time-profile` table.

Edge cases: the simulator's start time includes dyld work that a phone does not do. The emulator's GPU is software, so frame numbers say little about a real phone. A listing kept in the last 10 minutes skips the network, so test a stale one too.

## Crawler rules and the phone-specific store button (2026-12-04)

1. A request reaches Cloudflare. The custom rules in `scripts/cloudflare-bots.sh` run in this order of meaning: block the four crawlers by user agent, challenge scraping tools on the site's host, challenge a `/watch/` visit with no referrer. A real browser passes a challenge without a click. A verified good crawler (`cf.client.bot`) skips the two challenges but not the block.
2. The API has one rate limit: 100 requests in 10 seconds per address, pictures left out.
3. `robots.txt` (`apps/web/src/app/robots.ts`) says the same to polite crawlers, and also keeps `/watch/` and `/search` out of search on the site's host.
4. The ad page (`apps/web/src/app/app/page.tsx`) draws both store buttons. `usePhone()` in `store-button.tsx` reads the user agent after load. An Android phone hides the App Store button, and an iPhone hides the Google Play button. Anything else shows both.

Edge cases: the deploy check in `.github/workflows/deploy.yml` sends its own user agent and a referrer, or the rules would challenge it. An iPad that asks for the desktop site looks like a Mac and sees both buttons. A visitor with scripts off sees both. Recovery: if a rule blocks something it should not, run `scripts/cloudflare-bots.sh` after editing it, or remove the rule in the dashboard under Security → Security rules.

## Add link: app installed or not (2026-12-04)

1. A phone opens `app.akidev.live/add?url=...` (files: `apps/web/src/app/add/page.tsx`, `components/add-link.tsx`).
2. If the app is installed and the phone trusts the link, the app opens on its add sheet and the page never shows. This is not confirmed on real phones yet.
3. Otherwise the page shows the phone picture with the add sheet. On iPhone Safari, Apple's banner shows too (`addMetadataFor`).
4. The user taps "Open in Akidev" (`openApp` in `components/add-phone.tsx`):
   - Android Chrome: the intent link from `androidLink` in `lib/add-link.ts`. Installed: app opens. Not installed: Google Play with the install tag.
   - iPhone, Instagram, Facebook: `akimanga://` opens, and after two seconds without the page being hidden, the store opens (`add_app_missing`).
   - Computer: nothing happens.
5. Edge cases: a link with no valid `https` address shows "This link is not complete" and no banner argument. In an Instagram or Facebook browser, apps may refuse to open at all, so the user ends in the store.

Android install (added 2026-12-04): if the app was missing, Chrome opens Google Play with `referrer=...&add=<add link>`. After install, the first start of `MainActivity` calls `InstallLink.read`, which asks Play for the tag and calls `model.propose` with the add link. The add sheet then opens. Edge cases: no tag, a tag with another address, or an install from outside Play do nothing. Play not answering means a retry at the next start.

## Launch count by user agent (2026-12-07)

1. An app starts, or comes back to the front ten minutes or more after its last check (since 2026-12-28), and fetches `sources.akidev.live/read/v1/index.json` with the user agent `AkiManga/<version> (ios|android)`.
2. The Worker in `workers/sources-analytics` counts the request in PostHog (`sources_index_fetched`, random id per event, country and user agent only).
3. Cloudflare analytics shows the same request. Filter by host, path `/read/v1/index.json` and `requestSource: eyeball`.

Edge cases: an old app still sends `AkiManga/1.0` and counts as one group. A desktop build says `(desktop)`. Nothing in the user agent names a person or a device.

## Page heights in the long strip (2026-12-12)

1. The person opens a chapter. `ReaderModel.open` loads the page list and calls `peekShapes` for 18 pages around the start (`ReaderModel.swift`, `ReaderModel.kt`).
2. For each page not yet known, `ImageLoader.shape` (iPhone) or `AkiImageLoader.shape` (Android) asks for the first 32 KB with a `Range` header and reads the width and height from the head.
3. `noteAspect` stores the shape. Each strip row reads it, so a row that was drawn with a guess takes the real height at once. The strip is hidden while it is put back at the saved place, so this first change is not seen.
4. While the person scrolls, `report` calls `peekShapes` again around the page on screen. The next chapter's first 15 pages are read the same way when `prefetchNewer` runs.
5. When the picture arrives, its height already matches the row, so nothing moves.

Edge cases: a source that ignores `Range` sends the whole body, and the app reads 32 KB and stops. A request that fails, or a head with no size in it, keeps the old guess (the average of pages seen, or 1.4 times the width). A page is asked for only once per reader session. The result is not saved: opening the chapter again reads the shapes again.

## Loading skeletons (2026-12-12)

1. The person opens Discover, a series, or a book catalogue for the first time. Nothing is saved on the phone yet.
2. The screen shows a skeleton at once: `AkiFeedSkeleton` for the feed, `AkiListSkeleton(rows:)` for lists (`UI/AkiSkeleton.swift`, `AkiSkeleton.kt`). It fades slowly, takes no taps, and a screen reader says "Loading".
3. The answer arrives. The real rows replace the skeleton in the same place and at the same size, so nothing moves.
4. "Show more" in a catalogue: the button gives way to two skeleton cards, then the new rows come in below the old ones.

Edge cases: when the phone already has saved data (a second visit), the saved rows show and there is no skeleton. If the answer fails or takes too long, the skeleton gives way to the normal error with "Try again". I saw that after a 40 second delay. With Reduce Motion on, the skeleton does not fade.

## The presenter ad: how it is built (2026-12-12)

1. ElevenLabs makes the parts. The presenter picture, four voice lines and two face clips sit in one flow, "Akidev presenter ad". The picked files are saved in `design/ad/ugc/eleven/` (`presenter.png`, `vo*.mp3`, `face1.mp4`, `face2.mp4`).
2. The app is recorded. `xcrun simctl io <udid> recordVideo` records the "Akidev Ad" simulator. The two recordings are in `design/ad/ugc/rec/`: `b-library-continue.mov` (Library, series, Continue, reader taps) and `c-download.mov` (long press, Download).
3. `sh cut.sh` (run in `design/ad/ugc/`) cuts the recordings into six short clips and one still, blurs the source chip, and builds one sound file. All of it goes to `video/assets/`.
4. `video/index.html` is the film. It is one HyperFrames page: the clips, the made-up pop-up scene, the words, the tap rings and the end card, each with a start time.
5. In `design/ad/ugc/video/`, `npx hyperframes check` tests the page and `npx hyperframes render -o ../out/akidev-ugc-v1.mp4 --video-frame-format png` writes the film.

The order of the film: hook (face, 0 to 5.3 s), problem (pop-ups, to 11.05 s), turn (face, to 14.9 s), no ads (reader, to 20.1 s), your place (Library to reader, to 24.1 s), download (to 27.56 s), three claims (to 30.13 s), end card (to 33.6 s).

Edge cases: the recordings drop frames while the screen is still, so `cut.sh` evens the frame times first (`fps=30` before `trim`). A face clip link from ElevenLabs works only with its full address and stops working after some hours, so the files are saved. If a voice line changes, the times of the words in `index.html` must change too: they were read from the pauses in the sound, not from a transcript.

## The presenter ad, second cut: what changed in the build (2026-12-12)

The steps of the first cut still hold. These are the new ones.

1. The made-up site is two files: `design/ad/ugc/site/index.html` (the reader page) and `site/go.html` (five ad pages, picked with `?k=verify`, `reward`, `vpn`, `update` or `download`). A tap on any of them opens the next ad page in a new tab. `index.html?sheet` also shows the "install the VPN app" sheet a moment after the first scroll.
2. The preview entry `ad-site` in `.claude/launch.json` serves that folder on port 8791. The simulator opens it as `http://mangaroom.localhost:8791/`.
3. On the "Akidev Ad" simulator: press Home first, then open the address, so the status bar shows no "back to Akidev" mark. Real taps make the tabs. `simctl openurl` does not: it loads each address in the same tab.
4. `xcrun simctl io <udid> recordVideo` records Safari into `rec/d-site.mov`. It holds the scroll, the sheet, five ad pages and the tab view with 20 tabs.
5. `sh cut.sh` now also cuts six Safari clips (`site`, `ad1`, `ad2`, `ad3`, `tabs`, `tabs2`), blurs the address text in them, and copies the phone frame and the two fonts into `video/assets/`.
6. `video/index.html` puts every clip inside `#screen`, and `frame.png` lies over it. Both sit in `#rig`, so one move of `#rig` moves the whole phone.
7. Render: `npx hyperframes render -o ../out/akidev-ugc-v2.mp4 --video-frame-format png` in `design/ad/ugc/video/`.

The order of the film is the same, with one change: the three claims and the end card are now one scene (27.56 to 33.6 s).

Edge cases: the recording file shows 0 bytes for a few seconds after the stop signal, then it is complete. The blur box has a fixed place, and Safari's bar is in a different place in the tab view, so the blur stops 0.3 seconds into the `tabs` clip. If the recording is made again, every cut time in `cut.sh` and every tap time in `index.html` must be measured again, because they were read from frames of this one recording.

## The presenter ad, third cut: the music in the build (2026-12-12)

1. The ElevenLabs music tool made `design/ad/ugc/eleven/music.mp3` from a plan of three parts (11 s, 16.5 s, 6.5 s).
2. `sh cut.sh` reads it as a fifth sound input. It lowers it by 13.5 dB, fades it in over 0.4 s and out over the last 0.4 s, and mixes it with the voice and the small pop sounds into `video/assets/sound.wav`.
3. Render: `npx hyperframes render -o ../out/akidev-ugc-v3.mp4 --video-frame-format png` in `design/ad/ugc/video/`. `index.html` did not change.

Edge cases: the music tool refuses a part text longer than 200 characters, and it refuses the "instrumental" switch together with a plan, so "vocals" is in the banned styles of each part. Both refusals come before any music is made. To change how loud the music is, change `volume=-13.5dB` in `cut.sh` and run it again.

## The presenter ad: where the build stands after the last cuts (2026-12-12)

This entry replaces the numbers in the two entries above it. The steps themselves still hold.

1. Music: `design/ad/ugc/eleven/music.mp3` is now the lively track. The calm first one is `eleven/music-soft.mp3`. In `cut.sh` the level is `volume=-24.5dB`, which puts the music about 20 dB under the voice. The owner asked for it to go down twice, so start there next time.
2. The "AI presenter" line is gone from `video/index.html`. The owner puts that note in the post description.
3. Final face clips: in the ElevenLabs flow "Akidev presenter ad" there are two new nodes, "Face 1 hook (final)" and "Face 2 turn (final)". They are copies of the draft nodes with the model changed from `heygen-avatar6-turbo` to `heygen-avatar6`.
4. A finished clip is saved from its signed link (`full_res_url` from the flow). The link stops working after some hours, so the file is saved at once as `eleven/face1.mp4` or `eleven/face2.mp4`. The drafts were renamed to `eleven/face1-draft.mp4` and `eleven/face2-draft.mp4`.
5. `sh cut.sh`, then `npx hyperframes render -o ../out/akidev-ugc-v7.mp4 --video-frame-format png` in `design/ad/ugc/video/`. `v7` is the current cut.

Edge cases: a final clip has the same length and the same sound as its draft, because both are made from the same voice file. So a swap between draft and final needs no change of times or gains. To go back to the draft acting of one clip, copy its `-draft` file over it and run steps 5 again. That costs no credits.

## The presenter ad: the build after the raw look and the new voice (2026-12-12)

This entry replaces the voice and face steps in the entries above it. The app recordings, the made-up site and the music are the same.

1. Voice: four speech nodes in the ElevenLabs flow "Akidev presenter ad", named "VO 1 hook (own voice)" to "VO 4 app lines (own voice)". Model `eleven_v4`, voice id `ZSdV2txqYI1DPJ2m7Dki`. Each run gives two takes. The picked ones are saved as `design/ad/ugc/eleven/own/vo1b.mp3`, `vo2b.mp3`, `vo3b.mp3` and `vo4a.mp3`. The old voice files stay in `eleven/` untouched.
2. Picture: node "Presenter still (raw selfie)" makes the still, node "Presenter raw selfie (picked)" holds the chosen one. A copy is `eleven/presenter-raw.png`.
3. Face clips: nodes "Face 1 raw, own voice (Aurora 2 draft)" and "Face 2 raw, own voice (Aurora 2 draft)". Each takes the picked still and one speech node, model `creatify-aurora-2` at 720p. A speech node feeds its active take into the clip, so after the clip is saved, check which take it used: run `silencedetect` on the clip and compare the pause times with the mp3.
4. The clips are saved as `eleven/face1.mp4` and `eleven/face2.mp4` (720 by 1280, 24 fps). The `v7` clips are now `eleven/face1-v7.mp4` and `eleven/face2-v7.mp4`.
5. `sh cut.sh` in `design/ad/ugc/`. It scales both face clips to 1080 by 1920 at 30 fps, and plays the hook clip 2% faster. It builds `video/assets/sound.wav` from the four mp3 files in `eleven/own/`, not from the sound inside the face clips.
6. `npx hyperframes check --json` and then `npx hyperframes render -o ../out/akidev-ugc-v8.mp4 --video-frame-format png` in `design/ad/ugc/video/`. `v8` is the current draft.

How the voice is fitted: the scene cuts in `video/index.html` did not move. In `cut.sh` each voice part has its own `atrim` and `atempo`, so the part ends with its scene. The pause times come from `silencedetect`, and the caption starts sit on those pauses.

Edge cases:

- The hook clip and its voice must have the same speed. If you change `atempo=1.02` on the first voice part, change `setpts=PTS/1.02` on `face1.mp4` to the same number, or the mouth and the words drift apart.
- A new voice take has new pause times. Then the `atrim` windows, the gains, the caption times `c1` to `c17`, the chips `k1` to `k3` and the end card times all need a new look. The face clips must also be made again, because they are locked to the take they were made from.
- The speech-to-text node in the flow is no help for caption times. It gave back the prompt with the style tags in it, and its word times were up to 0.4 s late.
- To get `v7` back: `design/ad/ugc/v7/` holds the `cut.sh` and `index.html` that built it. Copy them over the current ones, copy `eleven/face1-v7.mp4` and `eleven/face2-v7.mp4` back to `face1.mp4` and `face2.mp4`, then run steps 5 and 6 with `v7` as the name.

## Picks: the "People are talking about" screen (2026-12-13)

1. **The button.** On Home, next to the search field, a round `chats` button shows when `engine.picksEnabled()` is true. It is true when a saved source list starts with `https://sources.akidev.live/read/v1/`. It is false for everyone else. iOS: `HomeView.swift`. Android: `SearchRow` in `HomeScreen.kt`.
2. **Open.** A tap pushes the screen (`PicksScreen.swift`, `PicksScreen.kt`). iOS zooms out of the button. Android uses the same zoom the router gives a series.
3. **Load.** The model calls `engine.picks()` (`PicksModel`). The core (`Engine::picks` in `crates/manga-ffi/src/lib.rs`) does this:
   - no Akidev list saved: returns nothing;
   - a kept copy under 6 hours old: returns it;
   - else it downloads `picks.json` and `picks.json.sig` (`picks::fetch`), checks them (`picks::parse`), keeps the text and returns it;
   - if the download or the check fails and an older kept copy exists: returns that with `offline = true`.
4. **Show.** Round pills: All, Manhwa, Manga, Manhua (a pill with no picks is hidden). Under them, four rows of covers. A line says "Updated N ago".
5. **Open a title.** `PickDetailView.swift` / `PickDetailScreen.kt`. The page shows the cover, chips, genres, and up to 3 links (Reddit threads, Instagram reels) that open in the system browser. Then it searches every installed source that can search, at the same time (`engine.search` with the title). A result counts only if `engine.titleMatches([title] + names, found)` is true. A tap on a result opens the normal series page.

**Edge cases**
- No Akidev list: no button, no network call for picks.
- File missing, wrong signature, newer schema or too big, and no kept copy: the screen says the list is not available, with "Try again".
- Same, but a kept copy exists: the copy shows with "You are offline. This is the last list that was saved."
- List older than 3 days (the daily job failed): it still shows with its age, and the "Being read right now" row is hidden.
- A source is slow or broken: its row shows its own state and the others do not wait.
- No installed source has the title: one message, "None of your sources has it yet.", with a button to Sources.
- The person removes the Akidev list: the button goes at once and the kept copy is deleted. Installed sources stay.

**Not verified:** the grow or zoom animation by eye, the offline and "older than 3 days" states, a real phone, and the other-names search, because the live file has none until the job change is merged and runs once.

## Picks: what the list screen does (2026-12-13)

1. The person opens the screen from the chat-bubbles button. The app asks the engine for the picks (`PicksModel.load` on iOS, the same on Android). The engine gives the kept copy if it is under 6 hours old, else it fetches and checks the signature.
2. The page shows a header, the kind pills, and up to four sections in file order: new (hero carousel with a "1 / 12" counter), now (wide cards), week (top 5 ranked, "Show all 12" opens the rest in place), gems (posters). Each section has a one-line hint by list id.
3. A tap on any card opens the title page, which zooms out of that card.
4. **Edge cases.** A kind pill that empties a section hides it. All sections empty shows "No Manhua picks today" with "Show all kinds". No data and no kept copy shows "No picks right now" with "Try again". A kept copy with no network shows it with the offline line. A list older than 3 days hides "now". A missing cover shows a grey box, a missing rating hides the chip, a missing synopsis hides that line. Large text stacks the cover above the words in the hero and wide card and hides the synopsis in rows.
5. The files: `PicksScreen.swift` and `UI/AkiPicks.swift` on iOS; `PicksScreen.kt` and `PicksCards.kt` on Android.

## Usage reports: start-up and the Settings switch (2026-12-14)

1. **App start.** iOS: `AkiMangaApp` runs `Analytics.start(enabled:)` in a `.task` with `model.prefs.shareReports`. Android: `AkiApplication.onCreate` runs `Analytics.start(this, prefs.shareReports)`.
2. `start` returns at once if there is no token or it already ran. Otherwise it sets up PostHog, syncs the opt-out to Settings, and sends `app_opened` if reports are on.
3. **The switch.** Settings has a "Help improve Akidev" section (`reportsSection` on iOS, `reportsSection()` on Android). Flipping it saves `shareReports` and calls `Analytics.setEnabled`, which runs `optIn()` or `optOut()`.
4. **Off:** no events are sent, now or after a restart. The queue file keeps nothing new. The app still asks PostHog for feature flags, which carry the install id, app version, OS version, device type and time zone (no place, since `disableGeoIp` is on).
5. **On again:** events resume at once. On iOS the SDK's own saved opt-out is cleared by the sync step at the next start.

**Edge cases**
- No token in the build: every call does nothing, and the switch still works and saves.
- No network: the SDK keeps events in a file and sends them later (iOS: 20 events or 30 seconds, at most 1000 kept). An off switch stops new events from being kept at all.
- Reinstall: preferences are cleared, so the switch is on again.

**Not verified:** release builds with R8 and the real token, dark mode and large text for the new section, VoiceOver and TalkBack for the switch, and the privacy page and store forms (step 6).

## Flow: how one analytics event is sent

1. A person opens a screen or does an action. Example: the reader opens a chapter.
2. The code calls one generated function, such as `Events.chapterStarted(mode:from:resumed:)` on iOS and Android, `events.titleOpened({...})` on web, or `analytics_events::update_checked(...)` on desktop. The inputs are typed, so only allowed values compile.
3. The generated function turns raw numbers into buckets (for example 12 results become `6-20`) and calls the one send function of that app: `Analytics.track`, `track` or `analytics::capture`.
4. The send function hands the event to the PostHog SDK. The SDK saves it on the phone and sends it when there is a connection.
5. Screens use PostHog's `$screen` event with `$screen_name`. Web uses `$pageview`.

Crash reports: on Android, a crash goes to PostHog without its error message (`withoutCrashMessages` in `Analytics.kt`). It only happens when the PostHog project has Exception autocapture on, and today it is off. The iPhone app sends none.

Edge cases: if the person turns off "Share usage reports" in Settings, the wrapper stops all events, and feature flags still load. A build without a PostHog token never sends. To add an event: edit `content/analytics/events.json`, run `python3 content/analytics/generate.py`, call the new function. If someone sends a string name, `bash content/analytics/check-events.sh` fails.

## Installed sources follow their lists (2026-12-14, every list since 2026-12-28)

What the person sees: the Sources tab always matches the lists they added. A new source appears without a tap. A changed one is updated. A dropped source goes away.

1. **When it runs.** At app start (the start-up task in `AppModel`, on both apps), when the app comes back to the front (`MainActivity.onStart` calls `cameToFront()` on Android, `scenePhase` becomes `.active` on iOS), on pull to refresh on the Sources tab, and when the Sources tab opens. Coming back and the tab use `updateSources(force: false)`, which waits ten minutes after the last check that reached a list. A pull and the start-up check always run.
2. **The engine.** `Engine::update_sources` (`crates/manga-ffi/src/lib.rs`) reads the index of every added list with `repo::fetch_index`. A list that cannot be reached, whose signature does not match, or that is signed with another key than the first time, is skipped. If that is so for every list, the call fails, and the app does not count it as a check. For each list, in this order:
   - `adopt`: an installed source that belongs to no list and whose file is byte for byte the one offered belongs to this list again (the list was removed and added back).
   - `mirror_list`: what the list gained and dropped (step 3).
   - A source that has a newer version, or the same version with another file hash, is installed again.
   - `update_themes`: a theme with a newer version is downloaded, even when no source has a new version. It is not taken if an installed source would stop loading with it.
3. **What a list gained and dropped.** `mirror_list`:
   - It stops at once if the list has no sources.
   - The first look at Akidev's own list (`is_akidev_list(base)`) installs all of it. For any other list, `add_repo` records what it offers on the day it is added, so only what it gains later is installed. A list added before this version is recorded at its first check.
   - It reads the ids the list offered last time (`listing` row `akidev-list-seen`).
   - For each offered source that is not in that record, is not adult and is not installed, it calls `install_one`. If that fails, the id is not recorded, so the next sync tries again.
   - For each installed source that came from this list (`installed.repo` is the list address) and that the list no longer offers, it calls `remove_source`.
   - It saves the ids the list offers now.
4. **What comes back.** `update_sources` returns the ids that were installed, removed or updated. If the list is not empty, the app sends `sources_updated` with the count and re-reads its sources (`refresh()`), so the Sources tab changes at once.

Edge cases:
- **First sync after the update.** There is no record, so every offered normal source that is not installed is installed once. This can bring back a source a person removed by hand before the update. After that it is remembered.
- **A person removes a source by hand.** It is in the record, so it is not put back, even though the list still offers it.
- **No network, or the list address is down.** Nothing changes, and no message shows.
- **A source needs a newer app.** It is not installed, and it is tried again on the next sync. It installs after the app updates.
- **Adult sources.** The sync never installs them. The iPhone app never lists them.
- **A dropped source with series in the library.** The source is removed. The series stay in the library and History, but they cannot load chapters. The person can move them with Migrate, or delete them.
- **The person removes a list.** `remove_repo` clears its record. Sources already installed stay, and they stop updating until the list is added again.
- **A source pasted by hand.** It is kept with its theme merged in, so its file never matches a list's. It is never updated or removed.
- **Two lists offer the same source.** It follows the list it was installed from. If that list drops it, it is removed.


## Start-up: what runs, in order (2026-12-14)

Basically, this is what the phone does between the tap on the icon and the first screen, and what changed.

1. The app process starts. Android runs `AkiApplication.onCreate`. iOS runs `AppModel.init`.
2. The engine opens (`Engine::new` in `crates/manga-ffi/src/lib.rs`). It opens the database, loads themes and sources, and calls `downloads::clear_unfinished`. That last call now lists only `<source>/<series>` folders and removes `*.part` folders. It never opens a finished chapter. It used to walk every page file.
3. The models are built (library, updates, books, read aloud).
4. PostHog starts. On Android it starts on its own thread, so the first screen does not wait for it. On iOS it starts from the first view's `.task`.
5. The first screen draws.
6. Only after that, in the background, the app asks for the source list (`updateSources`, on the IO thread on Android) and then checks the library for new chapters (`refreshLibrary`).

Edge cases: if there is no `downloads` folder, the clean-up does nothing. If a chapter was half downloaded when the app stopped, its `.part` folder is removed at the next start, and the chapter downloads again. If `POSTHOG_TOKEN` is missing, the SDK never starts, so step 4 costs nothing.

## Survey and What's New: what a phone does (2026-12-15)

1. **Start-up.** The app starts PostHog. PostHog gives it the survey list (`/array/<token>/config`) and the flags (`/flags`). This works with reports off, but a survey never shows then, because surveys count as reports.
2. **What's New.** The app reads the flag payload for its own platform. Same version as the payload: it shows `new` once. Older version: it shows `missing` once a day, with an Update button. Newer version: it shows nothing. Bad or missing JSON: it shows nothing and does not crash.
3. **The survey.** The reader finishes a chapter, and the app sends `chapter_finished`. PostHog's code sees that this event starts the survey. It checks the hidden targeting flag, the 14-day wait and the "seen" record on the phone. If all pass, it hands the survey to `SurveyHost` (Android) or `SurveySheet` (iPhone).
4. **The sheet.** The app shows the survey only when it is calm: no reader open, no other sheet, and What's New already shown or not due. Each answer goes back to PostHog. The last one shows "Thank you".
5. **Edge cases.** Offline: the cached survey and flags still work, and the answers go out later. Reports off: no survey shows. A person closes the sheet: PostHog records "dismissed", and the survey does not return on that phone. A reinstall can show it again.
6. **Where to change it.** In PostHog: Surveys, "Reader feedback, version 1.12", and the two `whats-new-*` flags. Nothing in the apps changes.

## Flow: Welcome and the reader events (2026-12-17)

1. The Welcome screen shows (`welcome` screen event). A tap on "Add Akidev sources" sends `welcome_action` (`akidev`) in `WelcomeScreen.kt` and `WelcomeView.swift`, then calls `installAkidevSources` in `AppModel`. A tap on "Type a link" sends `welcome_action` (`address`).
2. `installAkidevSources` adds the list, then installs each source. It counts the installs and the seconds. At the end it sends `welcome_install_done` with `ok` (true or false), how many were installed and the wait.
3. If adding the list fails, `source_list_added` is sent with `ok = false` and a `failure` kind. If an install fails after the list was added, `source_installed` is sent with `ok = false` and a `failure` kind. The add sheet then opens so the person sees why. If the work is cancelled (the person leaves), nothing is sent.
4. The reader opens a chapter (`ReaderModel.open`). `chapter_started` is sent when the page list arrives. The first picture that shows sends `chapter_first_picture`. Each failed picture adds one to a counter. Strip mode only.
5. When the person closes the reader without finishing the chapter, `chapter_left` is sent once: how far (page over pages), how many seconds, whether the page list arrived, whether the chapter was reached by reading on, and how many pictures failed. On iOS this happens in `close()` in `ReaderView.swift`. On Android it happens in `flush()`, called when the reader screen leaves.
6. Edge cases. Pressing Home or closing the app sends nothing. A finished chapter sends nothing. If the page list never arrived, `chapter_left` has `loaded = false`. With reports switched off, none of these events are sent.


## Flow: bookmarks (2026-12-18)

1. In the reader the person taps the bookmark button. `ReaderModel.toggleBookmark` marks or unmarks the page at the top of the strip and sends `bookmark_toggled`. Nothing new is sent for the icon states.
2. The button follows `isBookmarked` (this page marked: solid, yellow) and `otherPageMarked` (another page of this chapter marked: empty glyph, yellow). With no mark in the chapter it is plain.
3. On the series page, the Bookmarks tab asks the engine for the marks of the series (`engine.bookmarks`). The engine returns every mark, with the chapter number and title when the chapter is in the list.
4. A row whose chapter is in the loaded chapter list opens the reader at that page. A row whose chapter is not in the list says "Chapter not in the list", ignores taps, and keeps its trash button.
5. Edge cases. The site drops a chapter: its marks show as "not in the list" and come back with a name if the chapter returns. Right after a restore the same happens until the chapters are fetched. The series page does not ask the site for chapters again within ten minutes, so use More, then Refresh, to see a change at once. A removed mark leaves the list and the database.


## Flow: asking a site, and what waits for what (2026-12-18)

1. **Every request to a site goes through `Fetcher::send`** (`crates/manga/src/fetch.rs`). One `Fetcher` belongs to each source. It keeps the source's rate limit (`rate_per_second`, a gap between the starts of requests).
2. **A plain GET that is already in flight is shared.** If a second ask for the same address and headers arrives before the first one ends, it waits for the first answer. It sends nothing and takes no turn in the rate limit. If the first one fails, both askers get the same error. A POST is never shared. A GET that comes after the answer arrived is a new request.
3. **Opening a series** (`SeriesModel.load` on Android, `SeriesView.load` on iOS) asks for the details and the chapters at once. For mangakatana, demonicscans and arenascans they are the same page, so the site is asked once. For the other sources they are two pages, and the second waits one gap.
4. **A list of titles** (popular, new, search) waits at most 12 seconds (`LISTING_WAIT` in `crates/manga/src/source.rs`). After that it fails as "could not reach", and the app shows what it remembered. Details, chapters and pages wait up to 30 seconds.
5. **The source list sync** (`Engine::update_sources`): it reads every added list at the same time. For each list the index and its signature are asked for together (`repo::fetch_index`). A list that is not reached or does not verify is skipped. Then, one list after another: `mirror_list`, then the sources that changed, then the themes that changed (see "Installed sources follow their lists"). New or newer sources are installed together (`install_together`). Their themes come first, each once, and only the ones the phone does not have byte for byte (`ensure_themes`).

Edge cases: if one source in a group fails to install, the others still install. A failed new source is not recorded as seen, so the next sync tries it again. A theme that cannot be downloaded fails the sources that need it, and the error is the same as before. A list in a folder without a trailing slash gets no early signature request, and is read as before.

## Flow: the daily picks job (2026-12-18)

All of this is in `~/projects/manga-sources/recs/recs.mjs`. The places to search are in `recs/recs-sources.json`. The workflow `.github/workflows/recs.yml` runs it every day at 00:00 IST and uploads the files.

1. **Collect Reddit.** `collectReddit`. For each subreddit of the map, one Composio call (`REDDIT_RETRIEVE_REDDIT_POST`, top of the week, 100 posts), then a pause of 3 seconds. `chooseReddit` keeps posts with at least 12 comments, not adult, not pinned, not removed, not older than 8 days, not read before, that ask for titles (`isRequest`). A subreddit that answers 429 three times goes to JustOne's Reddit search (`subreddit:NAME recommend`, at most 3 subreddits). If both fail, the run goes on with no Reddit.
2. **Collect Instagram.** `collectInstagram`. 3 keyword searches and 2 hashtag pages, taken in turns from the lists of the map (`rotate`). `fromSearch` and `fromHashtag` turn the two answer shapes into one post. `chooseInstagram` keeps comic posts (`isComic`) that are not read before. Posts from the last 14 days need 20 likes plus comments. Older posts need 1,000 likes and are marked `evergreen`. One account gives at most 2 posts.
3. **Collect TikTok.** `collectTikTok`. 3 searches (most liked, last week). `chooseTikTok` keeps comic posts with at least 3,000 likes. `collectGenres` is a separate pass, see the genre flow below.
4. **Read the comments.** `addComments`. Reddit: the 20 biggest threads through Composio. After 2 failures in a row (a rate limit, a bad key, an outage) the rest use JustOne (4 threads at most, a few comments each). Instagram and TikTok: the model Jev (`pickPosts`) says which 6 and 4 posts have titles in the comments. The first page of comments is read through JustOne. The slides of up to 12 carousels are read by Haiku (`slideTitles`), from the picture addresses that the search gave (no extra call, and not tied to a comment slot).
5. **Name the titles.** `extract`. A model reads each item in parts of 15 comments and returns title names with a stance. Complaints are skipped. Labels like "Name" are dropped (`parseTitles`).
6. **Match to AniList.** `match`. Matched titles are kept for good, a miss for 14 days. A name that is only a synonym goes to the model judge. At most 30 minutes are used (`RECS_MINUTES`). Items not reached are not marked read.
7. **Score and publish.** `buildPicks` makes the four lists. `buildGenres` makes 30 titles for each genre, and `splitGenres` turns them into one file for each genre and an index. Every file is checked to be under 240 KB, signed, and written. The workflow uploads each signature before its file, the index last, and checks that readers get the same bytes for every file.

Edge cases and what happens:
- **JustOne token missing:** the run stops at the start with "JUSTONE_TOKEN is not set".
- **JustOne call limit** (`MAX_JUSTONE_CALLS`, 50): the call that goes over fails, that search is skipped, and the run goes on.
- **A JustOne error:** the address holds the token, so it is never printed. The error shows the path and the status only.
- **All searches of a kind fail:** the lists are made from the other kinds and from the threads that are already in the state.
- **No new items at all:** the lists are made from the state alone, so they do not go empty overnight.
- **A title only on TikTok:** it can be in a list, with no link in the live apps.
- **Recovery:** run the workflow again. Read items are skipped, and the unread ones are collected again.

## Flow: the genre files (2026-12-18)

Basically, each genre has its own signed file with up to 30 titles, so a phone loads only the genre that a person opens. No app in a store reads them yet (that is app 1.13).

**What the job writes** (next to `picks.json`, at `https://sources.akidev.live/read/v1/`):
- `picks-genre-<id>.json` and `.sig`, for example `picks-genre-sci-fi.json`. It is a `picks.json` with one list, so the apps read it with the code that already reads `picks.json`. The id of the genre is inside the signed text. A signature does not tie a file to its address, so app 1.13 must compare `lists[0].id` with the genre it asked for. Without that check, a signed romance file is accepted at the address of horror.
- `picks-genres.json` and `.sig`. This is the index: `schema 2`, no picks, and for each genre `{id, title, count, file}`. An old app that tries to read it as a picks file refuses it, because the schema is a newer one. It is uploaded last: when it lists a genre, the file of that genre is already there.

**Where the 30 titles come from.**
1. `genreCandidates` takes every title that AniList puts in the genre (or tag, for Isekai and Martial Arts), not overhyped, none of the blocked tags, the best-talked-about first. Old threads count. The report prints how many titles each genre knows and how many of the 30 are in two threads or more.
2. `buildGenres` keeps the first 30 (`genres.size`). A genre with fewer than 8 (`genres.min`) gets no file. The old file of that genre stays in R2 but the index no longer lists it.
3. So the first 30 titles come from what every daily run already reads. The genre pass below only adds more evidence for the genre.

**The genre pass** (`collectGenres`, every daily run, and on demand):
1. `genresToSearch` takes the 3 genres (`genres.per_day`) that were searched longest ago. A genre that was never searched comes first. The state keeps `genres[id] = {day, searches}`: the day it was last done, and how many searches were made for it.
2. For each genre, one search through JustOne in Reddit: `subreddit:<subreddit> <Genre> <word>`. `searchPair` picks the subreddit (r/manhwarecommendations or r/MangaRecommendations) and the word (recommend, best, underrated, hidden gem) from the number of searches made for the genre. All 8 pairs come once before one comes again, whether the searches were made by a daily run or an on-demand run.
3. `chooseReddit` keeps the biggest threads that ask for titles, with at least 8 comments, of any age, not read before, and that say the genre in their title or text (`genreWords`: the search also gives threads about other things). Genre threads are small (5 to 70 comments). Each is marked with the id of its genre, and the log says how many new threads each genre got.
4. The comments are read through your Reddit account. Genre threads have their own slots (`comments.genre_reddit`, 48: 8 genres, with 2 searches of 3 threads each), so they never take a slot of today's news. A thread with no slot is marked partial and is not marked as read.
5. The genre items are read after the daily items. If the time is up, the genre is not marked as done, and it comes first again the next day.
6. `markGenres` marks a genre done (`searches` plus the searches made, `day` today) only when its searches worked and every item of it was marked as read in the state. A thread that is partial (no comments read) or whose AniList lookup failed is not marked as read, so its genre stays first in line. A test with one comment slot proves it.

**On demand.** In the workflow "picks" press "Run workflow" and write genre ids in `genres`: `sports,isekai`, or `all`. Then the daily searches are left out and the run has 45 minutes for the genres (1 to 3 minutes for each). Do about 8 genres at a time.

**Edge cases.**
- **A search fails:** the genre is not marked done. It comes first the next day.
- **An unknown genre id in `genres`:** the run stops at the start with "unknown genre: ...".
- **Fewer than 30 titles:** the file has fewer. The index says how many (`count`).
- **A file is too big (more than 240 KB):** the run stops before it writes anything. One file is about 35 KB.
- **The index and a file disagree for a moment:** the index is uploaded last, so a reader sees an old index with new files, never the other way.
- **Recovery:** run the workflow again. Done genres are skipped by the oldest-first rule.

## Flow: the picks page, genres and the refresh (2026-12-19)

Files: iOS `apps/manga-ios/App/PicksScreen.swift` and `PicksModel.swift`. Android `apps/manga-android/app/src/main/kotlin/live/akidev/manga/manga/PicksScreen.kt`, `PicksModel.kt` and `PicksCards.kt` (`GenrePills`). Engine: `crates/manga/src/picks.rs` and `crates/manga-ffi/src/lib.rs`.

1. A person with Akidev's source list taps the chat button next to the search bar. The page opens.
2. The model asks the engine for the kept copy: `picks_kept` and `pick_genres_kept`. These read the local database only. If a copy exists, the page draws it at once. If not, a skeleton shows.
3. In the background the model calls `picks_refresh`. If the last good check is under five minutes old, the engine returns the kept copy and makes no call. Else it fetches `picks.json` and its `.sig`, checks the signature and keeps the text.
4. If the new file has a different `generated` date, the page swaps it in. The "Updated 25 minutes ago" line changes with it. If the date is the same, nothing moves.
5. The model also calls `pick_genres_refresh` (same rule, same five minutes). The pills appear when the index has genres. With no index, no pill row shows.
6. A person taps a genre pill. The event `pick_genre_chosen` goes out. The model shows the kept list of that genre if there is one (`pick_genre_kept`), then calls `pick_genre_refresh`. That call fetches `picks-genre-<id>.json` and its `.sig`, checks the signature, and checks that the file has one list with the same id.
7. The genre page shows a ranked list of 10, and "Show all" opens the rest (up to 30). A tap on a title opens its page and sends `pick_opened` with the list `genre`.
8. Back from a title shows the same page: the same pill, the same place in the list. On Android the page stays composed under the title. On iOS the page runs the same check again, and the five-minute rule makes it free.
9. A pull to refresh calls the same engine functions with `force` on, so the five-minute rule is skipped, and sends `picks_refreshed` with `ok`.

Edge cases:
- **No kept copy and no network.** The page shows "No picks right now" with "Try again".
- **A copy is shown and the network fails.** Nothing says so. The old copy stays.
- **A genre has no kept copy and fails.** The page shows "Nothing in <genre> yet" with "Try again".
- **A genre file that is signed but is another genre's file.** Refused. The page treats it as a failed load.
- **The job stopped for three days.** The "Being read right now" list is hidden on Top picks. The genre lists stay.
- **Akidev's list removed.** `remove_repo` forgets all kept picks, genres and genre lists.

## The picks page, one list (2026-12-19, iPhone and Android)

This replaces steps 1 to 9 above for both apps. On Android the same steps live in `PicksModel.kt`, `PicksScreen.kt` and `PicksCards.kt`.

1. On Home, the round chat button shows when Akidev's list is added.
2. A person taps the button. The page zooms out of it. `PicksModel.load` reads the kept copy (`picks_kept`, `pick_genres_kept`) and picks the first list as the place (`settle`). The page draws the pills and the list at once.
3. The network check runs after that. Only a newer `generated` date changes the screen. A genre index that comes later adds its pills at the end of the row.
4. A person taps a list pill. `PicksModel.choose` changes the place and sends `pick_list_chosen`. The list under the pills changes. The hint line changes with it.
5. A person taps a genre pill. `choose` sends `pick_genre_chosen`. The model shows the kept list of that genre if there is one, then calls `pick_genre_refresh`. A genre with no kept copy shows the yellow ring in the middle of the screen until the file comes.
6. A tap on a row opens the title page with a zoom and sends `pick_opened` with the list id (or `genre`) and the place.
7. Back from the title shows the same pill and the same list. A pull to refresh calls the same engine functions with `force` on and sends `picks_refreshed`.

Edge cases:
- **Nothing kept and the first check is running.** The page shows its title and the yellow ring in the middle of the screen. There are no pills yet.
- **Nothing kept and the network fails.** "No picks right now" with "Try again". "Try again" shows the ring again while it asks.
- **A genre has no kept copy and fails.** "Nothing in <genre> yet" with "Try again".
- **The chosen list is gone from the file.** The page moves to the first list.
- **The job stopped for three days.** The "Right now" pill is left out. The other lists and the genres stay.
- **Largest text sizes.** The number goes, the kind and the thread count sit on two lines, and the title can take three lines.

## Flow: the web player's new controls (2026-12-20)

1. **Speed.** The button, or `<` and `>`, calls `changeSpeed` in `player.tsx`. It saves the speed (`writeSpeed`), says "Speed 1.25x" and sends `playback_speed_changed`. `applySpeed` sets `playbackRate` and `defaultPlaybackRate`. It runs again when metadata loads, because a new source puts the rate back to normal.
2. **Speed in a party.** `speedChosen` is false when `party.role` is not `none`. The button, the panel and the keys do nothing, and the picture runs at 1x plus the guest's own small corrections.
3. **Subtitle timing.** The panel (Captions button) shows the tools under the list once a subtitle is on. A step calls `shiftSubtitles`, a frame-rate fix calls `fixRate`, Mark calls `markSync`. All go through `changeTiming`, which keeps the value (`timingNow`, for keys held down), saves it for that file and sends `subtitles_adjusted`. `applyTiming` moves the cues, from their own times kept in a `WeakMap`.
4. **Two places.** First Mark stores where the line is in the file (`fileTime`) and the video time. Second Mark, if at least 60 s apart in the file, gives the new timing through `twoPoint`. Too close shows "Pick a place at least a minute apart" and keeps the first mark. Changing the subtitle file forgets the marks.
5. **Subtitle look.** `changeStyle` saves the choice and the frame gets `data-cue-*` attributes. `globals.css` styles `video::cue` from them.
6. **Picture in picture.** The button shows only when `document.pictureInPictureEnabled` is true. A refused request (the video is still loading) does nothing.
7. **Fullscreen.** `requestFullscreen` on the frame, or on iPhone `webkitEnterFullscreen` on the video (system controls, and our subtitle look and panels are not shown).
8. **Double tap.** A second tap within 250 ms. Touch, left or right third: seek 10 s and send `player_feature_used`. Anything else: fullscreen.
9. **Lock screen.** `mediaSession` gets the title and handlers while the player is up, and clears them on the way out.

Edge cases:
- **Storage blocked.** Every saved value falls back to its default and nothing throws.
- **A damaged or silly saved timing** (a stretch under 0.5 or over 2) is ignored.
- **No duration known** (a live playlist): the number keys, seek and the position on the lock screen do nothing.
- **Picture in picture not offered** (Firefox, some phones): no button, `i` does nothing.

## Flow: a play that fails, and the language setting (2026-12-20)

1. **First ask.** `watch/[key]/[id]/page.tsx` reads `akidev.language` after the page loads (`languageRead`), then `usePlay` sends `POST /v1/play` with `language`. It waits for that read so the first ask already has it.
2. **Server.** `Player::resolve` sorts the releases (`play.rs`: needs encode, heavy, then `language_rank`), tries them, and answers one of three ways: ready, `available:false` (nothing found, or time ran out), or `available:false` with `retry:true` (`Outcome::Failed`: releases existed, none played, time is left).
3. **Retry.** With `retry`, no picked version and not a guest, the page asks again after each failed answer, twice at most and starting no new ask after 150 s (`AUTO_RETRIES`, `RETRY_BUDGET`), counted for one search (episode, release, what failed, language: the `search` key), so a later language change gets its own retries. `askedAfter` stops the effect asking twice for the same answer. Each ask sends `version_switched` (none_played). The screen says "That one did not start. Trying another version." and has a "Choose a version" button for a host.
4. **Failure card.** After the last try the card says "We could not start this", with "Try another version" and "Choose a version". Try another version is `tryAnother`: it leaves out the release that failed (the pick, if there was one, and forgets the pick), or, with nothing to leave out, asks once more, and the server puts what failed at the back. If the viewer had picked the version, the card says "That version did not start" instead. A guest sees the plain "Nothing playable yet" card. It sends `error_shown` and `playback_failed` (no_source). Without `retry` the card says "Nothing playable yet" and the button says "Try again".
5. **A version that starts but shows nothing.** `player.tsx` has a 45 s timer from the moment the source is set. If there is no first frame and the video is not paused it ends the telemetry as failed and calls `onError("This version is taking too long to start.", true)`. An hls.js fatal error that it cannot recover from does the same. The page gives that release up (`giveUp`, then a new ask) when the viewer did not pick it, this is not a guest, and it is within 60 s of the link and under 3 switches. Otherwise it shows the message in a toast with "Try another version".
6. **Versions panel.** Opens from the player's Versions button, the waiting screen or the failure card, and sends `versions_opened`. It loads `GET /v1/releases`. Chips come from the `languages` of the rows (`languagesFound`). A tap on a chip calls `chooseLanguage`: saves it, clears the pick, the skipped list and the held release, and asks again from the same second. A tap on a row calls `choose` and sends `version_picked`.
7. **Language note.** If a language is set, nothing was picked, and the played release does not name it first, the page shows "No version says Hindi. Playing the best one." for 8 seconds. It sends `language_result_shown` once per release (matched or not_found).

Edge cases:
- **No language set:** the order is as before, no note, no event.
- **A language no row names** (or one with no words in the sources document): the chip shows with (0), the panel says "No version says X. These are the ones found." and the best version plays.
- **Party guest:** never retried or switched by the page. A host's retry or switch changes the release the guests are told to play.
- **Picked version fails:** the toast gives "Try another version". The page never replaces it alone.
- **Server busy (503) or any other error:** unchanged, the old "This one didn't load" card with "Try again".
- **Storage blocked:** the language is not kept, and playing works.
- **An old server** (no `retry`, no `languages`): no retry, no chips, rows show resolution and size only.

## Flow: the installed web app (2026-12-20)

1. **First visit.** `layout.tsx` adds the manifest link, the iOS tags and the start pictures (not on `app.akidev.live`). `service-worker.tsx` sends `web_app_opened`, then registers `/sw.js` (production only). `app/sw.js/route.ts` fills the build id into `worker/sw.js`.
2. **Install of the worker.** It fetches `/offline`, saves it, and saves every `/_next/static/...` file named in it, and `/icon.svg`. No control of the page yet.
3. **Next visits.** Home (`/`): the worker answers from the `pages-<build>` cache at once and refreshes it behind (`homePage`). The page sees `renderedAt` is old and asks the API again. Other pages (`page`): network, but after 3 seconds a saved copy wins. Built files (`file`): saved copy first.
4. **Lists.** `query-provider.tsx` restores the saved home, catalogue and title lists from IndexedDB after the page loads, and saves them again when they change.
5. **Install card.** `install-prompt.tsx` waits 1 s, then (Android) shows Install and holds `beforeinstallprompt`, or (iPhone and iPad) shows the Share steps. It sends `install_prompt_action`.
6. **Update.** A new build gives a new worker file. On open, and when the app returns to the front, the page calls `update()`. The new worker installs and waits. The page shows "A new version is ready". Reload sends `"update"`, the worker calls `skipWaiting`, and the page reloads on `controllerchange`.
7. **Watching.** On play, `player.tsx` keeps the screen on (`keepScreenOn`) and, in fullscreen, locks landscape (`lockLandscape`).

Edge cases:
- **No network, page not saved:** the worker answers with the saved offline page, status 503. "Try again" reloads.
- **No network, page saved:** the saved copy opens. The lists come from IndexedDB, so the first screen draws, and new requests fail as before.
- **New build while the app is open:** the old page keeps working with its saved scripts until Reload. After Reload, old caches are deleted.
- **A saved page names scripts of an older build:** the worker keeps a page only if its `<meta name="build">` equals the worker's build, and deletes the kept copy otherwise. The old caches go away together at activation. So a page and its scripts come from one build.
- **Hidden toast on `/watch`:** it shows after the viewer leaves the player.
- **Worker broken in the field:** build with `SERVICE_WORKER=off` and deploy. The page stops registering and asks the phone's worker to update. The new script removes itself and the caches, then reloads the open page once.
- **No service worker support or private mode:** the site works as before, nothing is saved.
- **Wake lock refused or not supported:** playing works, the screen may dim.

## Flow: the desktop app card (2026-12-20)

1. `install-prompt.tsx` runs `desktopSystem()` once: Windows by the user agent, a Mac if it has no touch screen and Chrome does not report an Intel chip. Anything else is `null`.
2. One second after the page opens, the card shows (not installed, not dismissed lately, no party, not `/watch`, not `/download`, no update waiting). It sends `install_prompt_action` shown, via `desktop_card`.
3. "Not now": sends dismissed, saves the time in `akidev.install-dismissed`, hides the card for 30 days. "Download": sends accepted and `download_clicked`, saves the same key, and the link `/download/windows` (or `/download/mac`) answers with a redirect to the installer on GitHub, so the download starts with no page in between.

Edge cases:
- **Storage blocked:** the card shows again on the next visit.
- **Narrow desktop window:** the card sits above the tab bar, like the phone card.
- **Phone or iPad:** `desktopSystem()` is `null`, so the phone card logic runs as before.

## Flow: the buffering line (2026-12-20)

1. `player.tsx` shows "Buffering" while `ready` is false (a `waiting` event sets it false, `playing` sets it true). Inside that block it mounts `DesktopHint`.
2. `DesktopHint` checks `offerDismissedLately()` and `desktopSystem()`. After 3 s, if still mounted and not in a party, it shows the line and sends `install_prompt_action` shown, via `desktop_stall`.
3. "Get it for Windows" (or Mac) links to `/download/windows` and sends accepted and `download_clicked`, remembers the answer, and hides the line. The download starts, the film stays.
4. × sends dismissed and remembers it for 30 days. When the wait ends the block unmounts, so the next wait starts again from step 2.

Edge cases:
- **Linux, phones, iPads, Intel Macs known from Chrome:** no line.
- **Short waits (under 3 s):** no line, no event.
- **GitHub does not answer:** the route redirects to `/download`, and the viewer leaves the film.

## Flow: a picture that does not show (2026-12-20)

1. The telemetry effect in `player.tsx` ticks once a second while a version plays.
2. If the clock moved more than 0.2 s, the video is not paused, seeking or waiting, the page is visible and `readyState` is 3 or more, but `totalVideoFrames` is the same as last tick, a counter goes up. Any other tick sets it to 0.
3. At 3 in a row, and if no one else is in a party, the player sends `playback_picture_restarted`, then `pause()` and `play()`. It does this once for that version.
4. If the picture is still missing, the 45 s rule (`NO_PICTURE_AFTER`) and the viewer's own pause and play still apply.

Edge cases:
- **Party:** no restart, because a pause would reach everyone.
- **Browser without `getVideoPlaybackQuality`:** the count is undefined, so it never restarts.
- **Tab in the background:** no restart, a hidden page does not draw frames.

## Flow: the video fails to start (2026-12-20)

1. The `<video>` fires `error`. `player.tsx` calls `explainFailure(src, code)`.
2. It sends a HEAD to the stream. 429: daily-limit text, no retry button, no automatic switch. Code 4 with a 2xx answer: format text. Code 4 with anything else: "could not be loaded". Other codes: "Playback failed. The stream may have expired".
3. The page decides: for a format or load problem on a version it chose itself, within a minute, it tries the next version by itself (up to 3 times). Otherwise it passes `failure` to the player, which draws the message in the middle with "Try another version".
4. A first picture clears the message (`onStarted`). The Versions panel opens over it.

Edge cases:
- **Guest in a party:** no retry button, the guest plays what the host plays.
- **HEAD itself fails (offline):** status 0, so "could not be loaded".

## When the site is down (522)

1. `curl` on `akidev.live` always gets 403. That is the bot rule, not a fault. Use a browser, `https://api.akidev.live/health`, or `https://stream.akidev.live/s/x` (400 is good).
2. Check the server: `aws lightsail get-instance-metric-data` for `StatusCheckFailed` on `konflix` in `us-east-1`. If it is failing, run `aws lightsail reboot-instance --instance-name konflix --region us-east-1`. The containers start by themselves in under a minute.
3. Find the cause on the server: `journalctl -b -1 | grep -E "Out of memory|Could not set"`.
4. If a container is over its memory limit, it is killed and started again by itself. People see one failed load or a stream that stops, and a retry works. `journalctl -k | grep oom` shows it.

## Playing an episode that has no torrent

1. Play is pressed. The torrents are searched and tried first, as for any episode.
2. Nothing plays, so `links::find` (`crates/core/src/links.rs`) asks each addon in `links` for that series, season and episode. It keeps video files with that episode in their name, on a listed host: 1080p first, then 720p, 4K last.
3. The first one that answers a one byte range request is used.
   - Website: `LinkSource` in `apps/server/src/play.rs` reads it through `Origin::Link` and converts it.
   - Desktop: `link_resolution` in `apps/desktop/src/watch.rs` gives the address to the player.
   - TV: `download_link` in `crates/tv-ffi/src/lib.rs` gives it to the player.

What can go wrong:

- **The addon does not answer in 20 seconds:** the viewer sees the usual "no source found". Trying again asks again.
- **A file host refuses a link:** the next link is tried.
- **The link stops working or will not play:** "try another" skips it by its id (`link:` and the file name), which stays the same when the address changes.
- **Two hosts with the same file name** share one id, so "try another" skips both.
- **Watch party:** the host shares that id, and each guest asks the addon for its own address. A web guest of a web host finds its own.

## Flow: keeping the screen on in the desktop app (2026-12-30)

1. Four times a second, `WatchPage::tick` (`apps/desktop/src/watch.rs`) asks `is_playing`. If yes, it writes the time into `Backend.last_playing`.
2. Twice a second, `AkidevApp::check_in` (`apps/desktop/src/app.rs`) works out two things: is a video playing (the watch page is open and `last_playing` is less than a minute old), and is something being saved.
3. When either answer changes, the old lock is dropped and `keep_awake` takes a new one. Playing keeps the screen and the computer on. Saving alone keeps only the computer on, so the screen may go dark.

Edge cases:
- **Pause, the film ends, or it cannot be played:** the lock goes one minute later. Then the computer's own settings apply again.
- **Next episode, buffering, changing source:** the lock stays the whole time.
- **Leaving the watch page:** the lock goes within half a second.
- **A download starts or ends during a film:** the lock is swapped, and the screen stays on.
- **The system refuses the lock:** the film plays on, the screen may go dark, and the log says "could not keep the computer awake".
- **To check on a Mac:** `pmset -g assertions` lists `akidev` with "Playing a video".
