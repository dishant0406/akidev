# Design decisions

Each entry says what we chose, why, what we turned down, and what it costs. New entries go at the bottom.

## The skins only draw (2026-11-21)

**Chosen.** The desktop app and the website do not hold lists of tabs, sorts, genres or home rows. They read a
`screens` section of the signed sources document (`sources.json`, now in the akidev-sources repo). Core reads it
(`core/src/screens.rs`, `sources::screens()`). The server sends it at `GET /v1/screens`. The desktop app calls
core directly. The website asks the server.

**Why.** There were four copies of the same lists (desktop home, server home, desktop browse, website
constants). A change meant four edits and a release of each. Now it is one edit and a publish.

**Turned down.** Calling the server from the desktop app. The desktop works offline and has no extra hop, and
the app is still thin: it only reads data.

**Costs.** A new field means an old app ignores it, but a new app reading an old live document must still work.
So `screens()` falls back to the copy built into the app, and `image_hosts()` adds the built-in hosts to the
live ones.

## One built-in copy beats a "required" flag (2026-11-21)

**Chosen.** When the live document lacks something newer (screens, image hosts), code falls back to the
embedded document. When it lacks something the code now needs from the JSON (`empty_when` for YTS, `headers`
for Prowlarr), we publish the document first and release second.

**Why.** A "this document needs feature X" marker is more machinery than the problem is worth. The two things
that need ordering degrade softly: a YTS empty answer counts as a failed request (not cached as empty, other
indexers carry on), and the Prowlarr fallback answers 400 (it only runs when others found nothing).

**Turned down.** Keeping the old `if def.id == "yts"` branch "just in case". That is the clutter we removed.

## An old-app gate before publishing (2026-11-21)

**Chosen.** `content/sources/check-old-apps.sh` builds the checker from an old release tag and runs it on a
document. `publish-sources.sh` runs it before signing.

**Why.** An installed app ignores unknown fields but refuses the whole document for a value it does not know
(a new hole name, a new kind, another `schema`). A refused document also stops tracker updates and
`min_version`. This is the one failure that strands every user, so it is checked by machine.

**Costs.** It builds an old tree (about a minute the first time). The default tag is `desktop-mac-v0.1.17`;
set `OLD_REF` to the oldest release you still support. Today the repo copy of `sources.json` is refused by
v0.1.24 because of the unreleased Kitsu holes, and that is the gate working.

## Image hosts come from the providers (2026-11-21)

**Chosen.** Each provider lists `image_hosts`. The image proxy allows those, the built-in ones, and anything
in the `IMAGE_HOSTS` setting.

**Why.** A new catalogue's posters were refused until someone edited an env var and redeployed.

**Turned down.** Deriving hosts from `base_url`. Four of the eight old hosts (`kitsu.app`, `metahub.space`,
`media-amazon.com`, `tmdb.org`) are not the base address of any provider.

## Plugins: unsigned, desktop only (2026-11-21)

**Chosen.** A plugin is one JSON file (`core/src/plugin.rs`). It adds indexers, subtitle sources and
catalogues (providers, with home rows) after the built-in ones. Every address must be a public https address. It can add, never replace. The desktop loads it
from `<data folder>/plugins`. The server never does.

**Why.** "Anyone can add their own torrent list" is the part that works fully today. A shared server must not
call hosts a stranger chose, so the website only uses the signed list.

**Turned down.**
- Updating a plugin from its link in the background. A refresh could quietly add new hosts. Adding the link
  again is the update.
- A file picker. A drop-in folder plus Reload is less code and works the same.

**Also.** The shared HTTP client (`core/src/http.rs`) does not follow a redirect to a private address, so a
plugin's host cannot bounce a request to the viewer's own machine or network.

**Costs.** A public name that resolves to a private address (`127.0.0.1.nip.io`) is not caught. The plugin is
not checked for what it finds, only for where it talks. Settings says so. Installing a plugin that would stop
another one working is refused, and the old copy is put back.

## Kinds are small ids with a shape (2026-11-21)

**Chosen.** `Kind` (`core/src/model.rs`) is a copyable id, not an enum. The three built-in kinds are constants
(`Kind::Anime`, `Kind::Series`, `Kind::Movie`), so most of the code did not change. A plugin can bring more
(`Kind::register`). A kind has a `Shape` (anime, series, movie) that says how its keys, episodes and playback
work, and code that used to match on the kind matches on `kind.shape()`. Saved data that names a kind nobody
has declared (a plugin that was removed) still reads, as a series.

**Why.** A new kind was impossible without Rust changes, and about 60 places named the three. Now the apps ask
the kind what it is like.

**Turned down.** A `kinds` section in the signed document. An old app refuses a document with a kind it does not
know, so it would have to be in the schema 2 feed (`sources-v2.json` (in the akidev-sources repo), see "Two feeds, one version"). Nothing
needs it yet: plugins load only in new builds.

**Costs.** The registry is global and keeps its names for the life of the program (at most 32, each 1 to 16
letters). A kind a plugin declared cannot be declared again with another shape until the app restarts. The
website still knows only the three kinds, because the server never loads plugins.

## Id mappers replace the Kitsu flag (2026-11-21)

**Chosen.** The signed document has `mappers` (the Kitsu definition moved in from its own file). An indexer says
`"map": "kitsu"`. The holes of its request are named after the mapper (`{kitsu}`, `{kitsu_kind}`) and can be
anywhere in the request. The engine checks the mapped id has the exact shape `<mapper>:<title>:<episode>`.

**Why.** The Kitsu bridge was code that only worked with `{kitsu}` in the path, assumed AniList, and could not
be changed without a release.

**Turned down.** New hole names (`{mapped}`): an old app refuses a document with a hole it does not know. The
hole names follow the mapper's id instead, so for `kitsu` they are the ones that were already there, and the same
document works for old and new apps. The old `anime_kitsu: true` stays in the signed document for old apps.

**Costs.** One mapper is used for one search. A document from before `mappers` gets the built-in one.

## A request stays on the host it names (2026-11-21)

**Chosen.** An indexer's or a subtitle source's URL is its host with the request's path added after it. Right
before it is sent, `http::stays_on` checks the finished URL still has the same scheme, host and port. The shared
HTTP client also refuses to follow a redirect to a private address.

**Why.** A plugin's host is checked when the plugin is read, but a path like `@127.0.0.1:8443/x` would turn
`https://torrents.example.com@127.0.0.1:8443/x` into a request to this machine. An independent review found it.

**Costs.** One URL parse per request. A public name that points at a private address is still not caught.

## Two feeds, one version (2026-11-21)

**Chosen.** The signed document is published twice with one version number: schema 1 at the root of the feed (what
every installed app reads) and schema 2 under `/v2` (`sources::refresh_from` tries it first, and falls back to
the root when `/v2` is missing, forged or in a format it cannot read). `SCHEMA` is 2, and a build reads 1 and 2.
Today the two documents are the same apart from the number. The publish script derives `/v2` from the root document,
or uses `sources-v2.json` (in the akidev-sources repo) when there is one, and the daily tracker job refreshes both.

**Why.** An installed app refuses a whole document for a value it does not know, and a refused document also stops
tracker updates and `min_version`. With two feeds, a value only newer builds can read has somewhere to go that old
apps never look. I checked that a schema 1 build refuses a schema 2 document ("this app reads 1").

**Turned down.** Two full copies of `sources.json` in the repository (they would drift), and a "features" list in
the document (more machinery than the problem needs).

**Costs.** Same version in both, so a build prefers `/v2` when both exist and takes the root when `/v2` has the same
version only after the next bump. Two sets of files to publish, which the script and the workflow do together.

## Stream sources are a trait (2026-11-21)

**Chosen.** `server/src/play.rs` has `StreamSource` (a name, `honors_pick`, and `find`) with three implementations
(debrid, torrent, the Internet Archive) and one for a name in `STREAM_SOURCES` that is not a source. The old
`match` over three strings is `Player::try_sources`, which takes the sources as a list. The three bodies were moved
without change.

**Why.** The order, the pinned-release rule, the split of the time and the "which reason to tell the viewer" rule
were wired into one function that could not be run without a torrent engine and the network. Now they run against
fake sources in tests (`play::tests`), 9 of them: order, early stop, busy, a pick skipping the Archive, the time
share (a third, then a half, then all), no releases, an unknown name, and failure notes cleared by a success.

**Turned down.** A trait for `Origin` (the bytes) and the Archive as a JSON definition: nothing needs them yet. A new
debrid service is still a new Rust type that implements `StreamSource`; the trait makes that one type, not a change
to the loop.

**Costs.** One more indirection to read. The sources share the plan through `Search`, so a source that drops a
failed release also drops it for the next one, as before.

## Work not done, and why (2026-11-21)

- **Credits and privacy text from data.** The text is a legal statement. Which providers it names, and under
  which licence, is the owner's call.
- **The shared "bonus words" list.** The three lists mean slightly different things (one is a tie-break when
  merging, one rejects extras). Merging them would change behaviour.

## Titles from a plugin's catalogue say where they came from (2026-11-21)

**Chosen.** A key is `kind-provider~escapedid` for a plugin's catalogue (`media_id::qualified_id`), and stays
`kind-id` for the built-in ones. The provider is folded into the text that was already called `provider_id`,
so every function that passes an id around keeps working. `providers::detail` splits a key with a `~` and asks
that provider only. The app makes the episode ids of such a title itself.

**Why.** The built-in chain asks provider after provider with the same id, so a plugin's numeric ids would be
answered by AniList with the wrong title. A catalogue plugin needs its own keys.

**Turned down.** A `provider` field in every key (it would change every saved key in the library, history,
downloads and party links) and a key format for all providers (the same reason).

**Costs.** A key can be long with a UUID in it (each dash becomes `_2d`). A plugin's provider id cannot have a
dash, because a key is split at the first one after the provider.

## The data lives in its own repo (2026-11-21)

**Chosen.** `sources.json` and its README moved to a public repo, `dishant0406/akidev-sources`. This repo keeps only code.
`crates/core/build.rs` downloads the file to `content/sources/sources.json` (git-ignored) when it is missing, so every
build, local or CI, gets a built-in copy without any workflow step. `publish-sources.sh` needs `SOURCES_DIR`, a checkout of
the new repo, so what gets published is always what is committed there.

**Why.** Changing a source should not mean touching the code repo, and the code repo should be only the skeleton.

**Turned down.** A git submodule (reproducible, but every data change needs a pin commit here). A download step in each
workflow (six places to forget; `build.rs` covers all of them, plus the iOS and Android engine builds).

**Trade-off.** A build needs the network once, and it is not reproducible: it reads the newest `main` of the sources repo.
A bad commit there can break this repo's tests (`read_tests.rs`, `screens.test.ts` read the document). To pin an older copy,
put your own file at `content/sources/sources.json`. The old copies stay in this repo's git history.

## Credits and kind labels are data; the old flag is gone (2026-11-21)

**Chosen.** The footer credit, the names on the privacy page and the small label over a title ("FILM") now come from the
`screens` section (`about`, and `tag` on each tab), so the website has no list of sources or kinds of its own. The
`anime_kitsu` flag, and the built-in fallback for a document without mappers, were removed: `map` is the only way.

**Why.** Adding or dropping a catalogue should be one change to `sources.json`. There are no users on old documents, so
the compatibility code had no job left.

**Left in code on purpose.** The three shapes (anime, series, movie) are behaviour: how episodes are keyed and played.
The Prowlarr route and its URL and key are server secrets, which cannot live in a public document. The `schema 1`/`/v2`
feeds and the old-app check are still there; they only matter while old apps exist.

## Plugins can bring code, as WebAssembly (2026-11-22)

**Chosen.** A plugin may bring a `.wasm` file (named in the plugin JSON with its sha256). An indexer, a catalogue or a
mapper names an export in `code`. The module replaces only the *transport step*: it makes the requests (through one host
function, `akidev.http`) and answers with JSON. The source's own `response`/`card`/`list` definitions read that JSON, so
every check that exists (hash, episode and ranking rules) stays and a module cannot get a release past them. The engine is
`wasmi` (a pure Rust interpreter) behind the cargo feature `code-plugins`, which only the desktop app turns on.

**Why.** JSON cannot sign a request, log in or read a page. The owner wanted people to add their own service without a
code change in the app. WebAssembly because the owner chose it: authors can use any language, and it isolates well.
`wasmi`, not `wasmtime`, because a JIT is not allowed on iOS and the interpreter is small.

**Rules.** Fuel (300 million instructions), a memory limit, a wall clock, a request cap, an answer cap and a module size cap,
each tested with hand-written modules that loop, grow memory or flood requests. Every request is held to the public https
rules of a JSON plugin, to the hosts the source declared, and to the forbidden-header list. A signed document can never
carry `code`.

**Turned down.** Putting the module inside the JSON (base64, large) and giving the host crypto and HTML parser functions
(a bigger host surface; signing and parsing compile into the module instead). A scripting language (Rhai, QuickJS): the
owner picked WebAssembly.

**Not built.** Stream services as plugins: the desktop app has no way to turn a release into a playable URL except its own
torrent engine (debrid and the Internet Archive are code in the server), so it needs a new playback path in the app. A
Settings field for a plugin's login or key. Plugins on the website: the server does not turn the feature on.

## Stream services: a plugin turns a release into a link (2026-11-22)

**Chosen.** A plugin's `services` entry names a module export that wraps a debrid-style service's API. The app calls it
for `files` (what the service holds for the release) and then for `link` (the file the app picked). A module that needs time
answers `retry`, and the app does the waiting. The app tries enabled services before the torrent engine, for the best four
releases of the plan, within 20 seconds, and falls back to the torrent engine when none has the release. The link plays in
mpv as it is, so the player needed no change (it already shows no torrent stats when there are none).

**Why.** The desktop app could turn a release into a URL only through its own torrent engine, so a user could not bring a
service of their own. The module does only the service-specific calls; everything that needs judgement stays in the app.

**Choices inside it.** The app, not the module, picks the episode's file, with `releases::pick_for_identity`, which moved out
of the server so both use one copy. A module has no clock, so the app owns polling and the deadline. The link must be https,
public and on a host the plugin named (`media_hosts`). The key is typed in Settings, kept in the settings file (now readable
only by its owner) and given only to the module. Tried first by default, because it starts at once.

**Turned down.** Letting the module pick the file (it would have to reimplement the episode rules, and a wrong pick plays the
wrong episode). A Keychain for the key (a new dependency; the settings file is private enough for now). Request headers on
the link (TorBox's link carries its own token; add them when a service needs them).

**Not built.** Downloads to the library and Watch party from a service link. The server keeps its own TorBox and
Internet Archive code.

## The request cap is shared across indexers (2026-11-22)

**Chosen.** A search plans at most 96 requests (`MAX_PLANNED_REQUESTS`). When everything fits, nothing changed: the indexers'
requests stay in their own order. When the cap would cut the list, it is now shared out one request at a time across the indexers,
and each indexer keeps its requests in their own order.

**Why.** Before, the cap was filled one indexer at a time. A title with dozens of names (an anime with many AniList synonyms)
gave 76 requests to `nyaa` and 20 to `subsplease`, so the eight indexers after them were never asked, and a popular anime such as
`anime-16498-ep1` found no releases at all, on the website and in the app. Found while testing before the 0.1.28 release.

**Turned down.** Raising the cap (more load on every indexer) and cutting the number of names per title (fewer ways to match).

**Not changed here.** The season problem for anime is fixed in the next entry.

## Anime releases of another season go to the back (2026-11-22)

**Chosen.** An anime entry has no season number to filter on (its episodes are a flat count), so `rank_releases_by` now reads the
season the entry is from its titles ("Season 2", "2nd Season"; none means season 1). A release that names a different season
("S02E01" for the first season's episode 1) is not thrown away, it is sent behind the others.

**Why.** Found by watching the app: Frieren episode 1 started a Season 2 file, because it had more seeders. Same episode number,
wrong season.

**Turned down.** A hard filter. Some titles never say their season ("Jujutsu Kaisen 2nd Season" is written many ways), and a hard
filter on a guess would hide the right file. Moving it behind keeps it as a fallback.

## Plugins and stream services in Settings look like the rest (2026-11-22)

**Chosen.** One hairline between rows, no boxes around boxes, one line under each heading, and the Add and Save buttons sit inside
their field. A plugin row says what it brings and leaves out what it does not ("v2, 1 indexer", "v1, 1 stream service"). The
folder path shows with `~`. The long explanations were cut to one line each.

**Why.** The old section had paragraph help text, a button beside every field and a sentence about the folder. It read as
generated. The new one says only what a person needs to act.

## Manga sources can sign in (2026-11-22)

**Chosen.** A manga source can have an `auth` section. It says which fields the person types (an email, a password), which request signs in, and where in the answer the session is (`access`, `refresh`, `user`). Those session values become holes (`{access}`) in every later request, and an `authorization` header is added to requests to `base_url`. If a request gets 401, the engine asks the `refresh` request once and tries again. The code is `crates/manga/src/source.rs` (`sign_in`, `sign_out`, `refresh_unless_done`) and the shapes are in `def.rs` (`AuthDef`).

**Why.** Some sites (Asura is the one we looked at) have free titles and paid ones behind an account. Their sign-in is a plain POST that answers a token, so it fits the idea that the JSON controls everything. A company that wants to give us a source can give a token endpoint or an API key the same way.

**The safety rules.**
- The definition holds no secret, because a repository is public. The person types the account in the app.
- The engine never keeps the password. It keeps the session, and the app keeps that in Keychain or Keystore.
- The session goes only to `base_url`. The sign-in, the refresh, the logout and the headers never go to a mirror, because a mirror is another host.
- A password is never in an error message. A refused sign-in says "is the account right?".
- Fixtures use made-up accounts. `record` is not used for a sign-in, because it would save real tokens.

**Turned down.**
- Letting a setting hold the password. A setting only holds one of the options the definition lists, and it would be stored in the database.
- Sign in with Google and other redirects. They need a browser, and the app has no web view.
- A captcha or Turnstile token. Nothing here can pass a check.

**In the apps (same day).** The engine does not store the session itself. The app gives it a `SessionKeeper` (a small interface in `crates/manga-ffi/src/lib.rs`, with two calls: `load` and `save`). The engine calls `load` when a source loads and `save` every time the session changes, a refresh included. So the apps only hold a safe key-value store: `apps/manga-ios/App/SessionKeychain.swift` (Keychain, this device only, after first unlock) and `apps/manga-android/.../sources/SessionKeystore.kt` (AES-GCM with a key that lives in the Android Keystore). All the sign-in logic stays in Rust.

The screen is one sheet, drawn from the fields the definition lists, with the host the account goes to: `SignInSheet.swift` and `SignInSheet.kt`, opened from the source's own settings page (an "Account" row: Sign in, or the person's name and Sign out). It uses the app's small components only. Two new ones: a secure field and a labelled field (`AkiField`), because a form field keeps its name above it when it fills.

**Turned down in the apps.** Keeping the password so the app can sign in again by itself (the refresh does that without it).

## A chapter can say it is locked (2026-11-22)

**Chosen.** `chapters.chapter.locked` is an expression like the others (`"locked": "is_premium"`). Any text counts as yes except `false`, `0`, `no` and `null`. The engine keeps it as `Chapter.locked` and the library keeps it in a new `chapter.locked` column (database version 11, added by an `ALTER TABLE` with a default of 0, so an existing library is not touched). When a listing is read again the value is replaced, so a chapter whose early access ended unlocks by itself.

**In the apps.** While the person is signed out, a locked chapter shows a filled lock in the place of the read mark (muted, 20 pt, with the accessible name "Locked"). The icon is the state, so the line above the title is left as it was, unless the source gives its own word in `chapters.locked_label` ("Members only"). By default a tap opens the sign-in sheet first (when the source has `auth`), and the chapter opens as soon as sign-in works; `chapters.locked_action: "none"` only shows the lock and opens the chapter as usual. A signed-in person sees it as any chapter, because the site decides what an account may read.

**Why the lock replaces the read mark and no word is added.** The two marks mean different things in one slot and cannot both be true (a chapter you cannot open has not been read). An icon and the word "Locked" would say the same thing twice. The word comes from the source only when it says something more ("Early access").

**Why a flag from the site and not a guess from a failed request.** A failed read cannot tell "locked" from "broken", and the first tap would always cost a request and an error screen. The chapter list already says it (`is_premium` on Asura).

**Turned down.**
- Hiding locked chapters. Some people see them on the website too, and they read in order.
- Reading a date as the flag directly. A date in the past would still count as "yes". The `in_future` step turns a date into yes or no, and it is the source's JSON that says to use it.
- Dimming the cover of a locked chapter. It makes the row look disabled, and it is not: a tap does something.
- Colour for the lock (an accent or red). The app has one accent and it marks the current choice. The lock is a quiet fact.

## The video loop waits only a few milliseconds for events (2026-11-22)

Video felt laggy on 4K files. We measured it: the picture reached the screen about every 61 ms (roughly 16 fps) for a 24 fps film, and mpv dropped about 8 frames a second. Decoding and drawing were not the problem (a frame draws in about 6 ms, no decoder drops).

The cause was the loop in `apps/desktop/src/player.rs` that both reads mpv events and draws frames. It waited up to 50 ms for events, so frames were drawn late and mpv threw them away. Now it waits at most 4 ms. The same file then played at a steady 24 fps (frames 42 ms apart) and mpv dropped one frame in 40 seconds. CPU is about 30% of one core for 4K.

Rejected for now: drawing on the GPU instead of the CPU, which mpv's own header suggests for speed. The CPU path costs little on Apple silicon (about 20% of one core for 1080p), and the GPU path needs a large change in how GPUI shows frames. We will do it only if a real file still stutters.

Not tested: Windows, and files at 60 fps.

## A skipping catalogue is asked for one page, and a second only when the first is short (2026-11-22)

We measured the desktop app before changing anything. Home scrolls at 120 fps, a title page needs one request (about 120 ms), and the window opens in about 215 ms, most of it the graphics framework. The gap was in the network: a cold start made about 19 requests, and the banner waited for the slowest.

The cause: for a catalogue that pages by skip (Cinemeta, 48 titles a page), `crates/core/src/providers/list.rs` always asked for one page more than the row needed, "in case" titles were left out. The banner needs 6 titles and a row 24, so the extra page of about 120 KB was almost never used, but the banner waited for it.

Now one page is asked for. If it comes up short after titles are left out (not out yet, twice) and the catalogue goes on, one more page is asked for. Three cold launches each, alternating old and new: banner median 1808 ms before, 384 ms after; first row 546 ms before, about 270 ms after. Two tests in `crates/core/src/providers/read_tests.rs` cover both cases.

Not changed, on purpose:
- Rows that read a window of 3 pages (the date sort and genre rows). Reading fewer would show older titles in "New Releases", and Cinemeta's own genre address did not give matching titles in a test.
- Pressing Play takes about 13 s to the first frame, mostly torrent pieces (the file index at the far end of a 12 GB file, the resume jump). That needs a change in the torrent engine, so it was left for its own piece of work.

## Tried and left out: fetching the end of the file at the same time as the start (2026-11-22)

When Play is pressed, the torrent engine fetches the first 3 MB of the file and only then the last 3 MB, where an MKV keeps its index. mpv waited about 6 s for that index on a 4K file. We made the two fetches run together and compared old and new builds on the same release, alternating runs. The index was then local (mpv opened the file in 0.02 s), but the start of the file took about 6 s longer (2.2 s became 8.4 s) because both fetches share the same few peers. Total time to the first frame was about the same, with too few runs to tell. We reverted it.

What this tells us: a Play start of 10 to 20 s on a 4K WEB-DL is limited by how fast the swarm sends, not by the order we ask. The release ranker puts the healthiest swarm first (50 or more seeders), and that is often a 4K file. Changing that trades startup speed against how many seeders the pick has, so it is a product choice, not a bug fix.

## The arrows at the ends of a row fade the right way (2026-11-22)

The fade behind a row's arrow was drawn backwards: solid on the side facing the posters and clear at the edge of the screen. That gave a hard vertical line across the poster, with a bare arrow on it. In `apps/desktop/src/row.rs` the fade is now solid at the screen edge and clears toward the posters, 96 px wide instead of 64, and the arrow sits in a quiet disc (the same wash as the hover on a button) so it reads as a button. Checked on screen at both ends of a row. Not done: the website's rows, which were not looked at.

## The search icon always ends on a page of titles, and the web palette opens at once (2026-11-22)

The magnifier in the top bar now does the same in both apps. On a screen that is not a browse screen it goes to Browse (the app: `Route::Browse`, the site: `/search`, which with nothing typed shows every catalogue) and opens the Cmd-K panel on top, so closing the panel leaves the viewer on a page of titles and not on whatever screen they came from. On a browse screen (any catalogue tab or Browse) it just opens the panel. In the app the music screens keep their own panel, as before. The code is in `apps/desktop/src/app.rs` and `apps/web/src/components/topbar.tsx`.

The site's panel felt slow for three reasons, all removed: the dimmed backdrop faded in over 0.7 s (now it appears at once), the panel animated for 0.16 s (now 0.08 s, in a new `snap` animation in `tailwind.config.ts`), and the panel's code was only downloaded on the first open (now it is fetched one second after the page loads). Measured in the browser: the panel is on screen about 6 to 8 ms after the click. The party panel keeps the 0.16 s animation.

Checked on screen in the app from Home and from Browse, and in the browser on a title page. Not checked: a phone, or the music screens after this change.

## One pass over words, screen readers and type, in both phone apps (2026-11-22)

We went through every screen of the iPhone app and the Android app, three ways: the words, what a screen reader says, and how the text is set. We did it for both apps at the same time, with one shared list of rules and one shared vocabulary, so the two apps say the same thing.

The choices:
- Fix shared pieces in the shared parts. Icon buttons got a bigger touch area (44 pt on iOS, 48 dp on Android) without changing how they look. Icons are hidden from screen readers, so every control must have its own name. Tabs, chips and the tab bar say which one is selected. A new `digits` option (iOS) and `tabular` option (Android) keep changing numbers from jittering. Message helpers announce toasts and errors.
- Vocabulary: a source is one site, a repository is a folder of sources, "Sign in", "Remove" takes something out of a list, "Delete" erases data from the phone. Errors say what failed, then what to do. Titles use sentence case. No "OK", no "Oops", no "Are you sure".
- Error titles are specific ("Could not load this series", "Could not reach the site") and come from one helper, `describe(error, failed)`, on both platforms.
- Menu items are verb first ("Edit categories", "Change categories", "Delete series data").

Rejected: a shared string file for both apps. It would be cleaner, but it would mean a build step and a larger change than this pass needed. The cost of the choice is that the two apps can drift again, so check the other app when a string changes.

Not fixed, and why: a few colour pairs may be under 4.5:1 (red caption text, muted text on a pale chip, text on a dimmed card). Colours are a design decision, so they are listed for the owner. Menu actions that remove a source, repository or catalogue still act at once without a question. The page text of a book drawn on a canvas on iPhone has no screen reader text yet.

Checked: both apps build, the Android unit tests and lint pass, and the Sources and Discover screens on the iPhone simulator. Not checked: a screen reader (VoiceOver, TalkBack) on a real phone, and the largest text size on every screen.

## Long press on Continue reading and History (2026-11-23)

Chosen: a long press on a "Continue reading" card offers "Mark all as read" and "Remove from history". A long press on a History row offers "Remove from history". On Android a screen reader gets the same items as actions, because it cannot long press.

Why: the shelf had no way to drop a series you stopped reading. The library cards already use a long press menu, so this looks the same.

"Remove from history" is one engine call, `forget_history` (`crates/manga/src/store.rs`, exported in `crates/manga-ffi/src/lib.rs`). It deletes every progress row of that one series. History is built from progress, so there is no separate history table to clear.

Trade-off: this also forgets which chapters were read. Rejected: deleting only the unfinished row. The series would then stay in the History list, which is not what "remove" says. Another cost: it acts at once, with no question, like the other menu items in the library.

## Speed pass: what was slow and what was not (2026-11-23)

I timed things before and after, on a Mac and on the iPhone simulator. The numbers are the reason for each choice.

- Date and chapter-number reading built its regular expressions on every call. A chapter list reads two per row. They are now built once (`crates/manga/src/date.rs`). 2000 rows went from 1069 ms to 40 ms on the Mac. A phone is slower, so the win there is bigger in real time.
- The HTTP client spoke only HTTP/1.1. I turned on `http2` and `brotli` in `crates/manga/Cargo.toml`. Twelve parallel requests to one host went from about 252 ms to about 135 ms. The first request costs the same. It only helps a site that speaks HTTP/2 (a site that does not still works as before).
- The home feed asked every source for its popular and new lists on every open. A list the engine kept in the last ten minutes is now shown and not asked for again (`Engine.fresh_listing`). Pull to refresh and "Try again" still ask again. On the simulator a relaunch went from 3 listing requests to 0. The first launch with an empty cache is unchanged (4 requests). At most four sites are asked at a time, so the first sources answer first. Reading what was kept now happens off the main thread.
- A series that was opened in the last ten minutes no longer asks again for its details when the stored ones exist (it already skipped the chapter list).
- The library sorted its whole list up to three times for each screen draw (iOS). It now sorts once.
- Android covers: a cover that is still waiting for a connection is dropped when the last row that wanted it scrolls away. Before, a fast scroll left the covers on screen waiting behind dozens of covers scrolled past. A download that has begun is still finished and kept.

Measured and left alone: starting the engine takes about 2 ms (12 ms the first time), and every engine read is under 1 ms (the library after a write is 7 ms on a big library). The audit guessed 50 to 300 ms for start-up. That guess was wrong, so I did not move the engine off the main thread. Saving a 2000-chapter list takes about 10 ms, also left alone.

Not measured: the Android cover change and the iOS library change (no device scroll test), the Android feed request count (the Android app has no demo repository switch), and how much the library file grew from HTTP/2 and brotli.

Rejected: a cache inside `popular` and `latest` themselves. Pull to refresh would then need a flag in every call, and the apps already know when the person asked for fresh data.

Trade-off: a list can be up to ten minutes old. New releases on a site can show up that much later unless you pull to refresh.

## The phone app page: one phone that follows the text (2026-11-23)

Chosen: a new page, `/app` (`apps/web/src/app/app/page.tsx`), for the iPhone and Android app, with links to the App Store and Google Play. One phone stays on screen while the text scrolls past. The screen on the phone follows the text: a short recording of the app first, then a picture for each part (sources, a series, reading, library, books, read aloud). The phone turns a little for each part and follows the mouse.

Why: a store link alone does not say what the app is. The film we made already has the app on a phone, so the page reuses it. `/manga` stays as it was, because the App Store listing links to it.

The pictures are not the store screenshots. Those show a real series. The page uses the film's made-up art, taken by `content/manga/film/tools/web-assets.py`, and says so in the fine print. The words come from the Play listing and the app's own screens, nothing more. "Free" and the iOS 26 and Android 10 minimums were read from the stores and `build.gradle.kts`.

Details that matter:
- Yellow is used here (and nowhere else on the site) because this page is about the phone app, and the phone app is yellow. The rest of the site keeps amber for state.
- The store buttons are our own: a plain Apple mark and a play triangle, with text. The official badge art needs a download from Apple and Google, so it is not in. Swap it in if you want it.
- The phone turns on a critically damped spring (no bounce, about half a second), starting from where it is, so a new push or a new part never snaps it. Without motion allowed there is no turn, no video, and a short fade between screens.
- The phone is sized from the screen height (`svh`), so it fits any window. On a narrow screen only its top part shows above the text, so the store buttons are in view at once.
- A store click sends the same `download_clicked` event as the desktop page, with `ios` or `android`.

Rejected: a full-width background video. The film is square and crops badly on a wide window. Also rejected: scrubbing a video with the scroll bar. It costs a lot of work for little gain over six pictures.

Trade-off: the pictures and the recording are copies of the film. If the app changes, run the script again and copy the files into `apps/web/public/phone/`.

## The phone page lives on its own host, and has no site around it (2026-11-23)

Chosen: the page is shown at `app.akidev.live`, not at `akidev.live/app`. It is the same frontend, not a second app. The middleware shows the page `/app` at the root of that host, and `layout.tsx` leaves out the top bar, the footer and the providers that call the API when the host is `app.`. Caddy and the DNS script (`scripts/cloudflare.sh`) list the new host.

Why: it is a landing page. A short address is easy to say, print on a store page and share. A top bar full of anime, series and films, and a footer about downloads, would hide what the page is for.

Details: `/app` on the site redirects to the host (308), so there is one address. Any other path on the host redirects to the same path on the site, so no page of the site can appear without its top bar. Links from the landing page to the site (privacy, help, desktop app) use the full `https://akidev.live/...` address, because the host has none of those pages.

Rejected: a second Next.js app or container (a second build, deploy and set of fonts for one page), and route groups with two layouts (many pages would move for one page).

Trade-off: the layout now reads the `Host` header, as the middleware already did. The host name must match `app.` plus `NEXT_PUBLIC_SITE_DOMAIN`. In development, set that variable to `localhost:3100` and open `app.localhost:3100`.

## The phone page is bright, with one 3D phone (2026-11-23)

Chosen: the page at `app.akidev.live` is bright and quiet, like the phone app and unlike the dark site. One real 3D phone (three.js, built from code, lit by a studio room) plays the app on its screen inside one large grey panel. You can drag it, and the scroll turns it. Below it are the app's screens in a swipeable row, a short list of what the app opens, the privacy lines in large type, the questions, and a last block with the store links. The only colour besides black and white is the app's yellow, used as a highlighter on one word.

Why: the first version (a dark page, glowing gradients, tilted phones, a sticky phone with a blurred glow) looked like every generated landing page. We looked at Things, Bear, Overcast, Readwise Reader, Lusion, Apple and the Dribbble results for "app landing page". The pages that look expensive are calm. They have one real object, one accent and a lot of space. The Dribbble results were mostly the gradient look we had.

Details that matter:
- The bright look is the same token names with light values (`html[data-landing]` in `globals.css`), so every colour class on the page works unchanged. This is an exception to `design/DESIGN_PLAN.md`, for this host only: the phone app has its own look (`design/manga.md`).
- Type is one family (the site's Hanken Grotesk), weight 600, tracking -0.02em on large text, line height 1.05 to 1.15 on headings and 1.6 on body text. No uppercase labels. No gradients except one hard-edged highlight.
- Store links are plain black badges drawn by us. The official badge art needs a download from Apple and Google.
- The 3D phone is a progressive enhancement. The page draws a flat phone first and swaps in the 3D one when the browser is idle and WebGL works. The 3D code is a separate chunk (about 178 KB gzipped, measured in a production build), so the first picture never waits for it.
- The phone turns on a critically damped spring (no bounce, about half a second), so a drag or a scroll never snaps it. Vertical swipes scroll the page, sideways swipes turn the phone.
- There is a pause button for the video, because a loop that never stops needs one.

Rejected: a full-width video behind the page (the film is square and crops badly), a second phone model file (a model is a download and a licence to track, and the phone is simple), and scroll-pinned sections with a huge empty page (they looked fine on a desktop and bad on a phone).

Trade-off: this adds the `three` package. On a device that can run WebGL it is one more download after the page is ready, and it uses the GPU while the stage is on screen. Devices that cannot, or that save data, get the flat phone and lose nothing else.

## The phone turns through the app as you scroll (2026-11-23)

Chosen: the 3D phone is now the page's main show. A tall block of scroll holds one panel that stays on screen. As you scroll, the phone turns and changes size, the screen on it changes to the next part of the app, and the words beside it change. Dots under the words show the step and jump to it. Six steps: sources, series, reading, library, books, read aloud.

Why: the first version showed one phone you could drag. You asked for the phone to work and show the features as you scroll. The research (Apple's product pages, Awwwards scroll stories, the tutorials) agrees on one structure: a tall container with a pinned stage, where the scroll position drives the object.

Details that matter:
- The pose for each step is written in `POSES` in `feature-story.tsx`. The phone is always between two of them, so it is moving all the time the page scrolls. The turn alternates left and right so no two steps look alike, and the last step faces front.
- The screen swap is a fade between stacked pictures on the phone, in the middle of the turn. The first screen is the video.
- It is one panel, two columns on a wide window (words, then phone) and one column on a phone (phone, then words). The panel is always one screen high.
- A visitor who asks for less motion gets the plain row of screens, not a pinned tour.

Rejected: a long page of one-screen-high sections with the phone sticky beside them (the first design, which had big empty gaps and was bad on a phone), and a pre-rendered image sequence (it is heavy, and it cannot follow a drag).

Trade-off: the tour is about 5.5 screens tall on a wide window. That is long for a landing page. The dots and the fast scroll help, and the rest of the page (what it opens, privacy, questions, store links) comes right after.

## The tour fills the screen, with no container and no video (2026-11-23)

Chosen: the tour is the whole page's first screen and fills the window. There is no grey panel and no play and pause button. The opening words are the first picture of the stage, with the phone rising under them. As you scroll, the phone flies across the stage, turns and grows, giant words sit behind it, and the stage changes colour (white, grey, the app's Night theme for books, and its yellow for read aloud). The 3D canvas is as big as the window.

Why: you said the contained panel and the play button were not what you wanted, and that you wanted a full immersive 3D experience. The earlier panel was a box on a page. This is a stage.

Details that matter:
- The video is gone. Every screen is a still picture, so nothing plays on its own and no pause button is needed. The file `app-loop.mp4` was removed from `public/phone/`. `web-assets.py` can still make it.
- Each step holds its pose for half its scroll, then moves to the next pose. Before, the phone was always in between two poses and never at rest, which was hard to read.
- The giant words are behind the phone and the small text is in front, on the opposite side. On a narrow screen the words are above the phone and the text is below it, and the phone is smaller and nearer the middle.
- The phone sits under the opening words whatever the window size: the page measures the words and places the phone just below them.
- The drag works anywhere on the stage, but not on a link or a button, so the store buttons stay usable. Sideways drags turn the phone. Vertical swipes scroll the page.
- The opening's buttons leave the tab order once they have faded out. The heading stays in the page.

Rejected: keeping the video for the first screen (it needed a pause button and a loop that never stops), and a coloured background that changes for every step (we use four looks and tie two of them to the app: Night and the highlighter).

Trade-off: the stage is about 6.5 screens tall. A visitor who wants the store buttons later can use the last block of the page. The page works the same without WebGL, with a flat phone that moves and changes screen.

## The tour snaps to its steps (2026-11-23)

Chosen: one scroll gesture moves the tour by exactly one step, and none can be skipped. A wheel or trackpad is handled in code (`onWheel` in `feature-story.tsx`): the first event of a gesture scrolls smoothly to the next or the previous step, and the rest of that gesture is ignored for a moment. A touch screen and the keyboard use CSS scroll snapping with `scroll-snap-stop: always`. Snapping is on only while the stage is pinned.

Why: a hard flick, or a trackpad that keeps sending events after the finger lifts, carried the page past two or three steps, so visitors missed parts of the tour. Plain CSS snapping did not fix a single mouse wheel tick, because a tick is smaller than half a step and the page snapped back to where it was.

Details that matter:
- Snap points are at the start of each step (where the phone has reached its pose and rests) and at the end of the last hold. There is no snap point past that, so scrolling down from the last step leaves the tour.
- Snapping turns off outside the pinned range. With it on at the bottom edge, a small scroll was undone and the visitor could not leave, or could not come back.
- It does not catch pinch zoom (Control and wheel) or sideways scrolls.

Rejected: only CSS snapping (a single wheel tick did not move), and only code (touch and keyboard would still skip steps). Using both is a little more code and gives the same behaviour everywhere.

Trade-off: taking over the wheel inside the tour is stronger than normal scrolling, so a visitor cannot scroll slowly through a step. The tour is the point of the page, and the rest of the page scrolls as usual.

## No dots, and the words never meet the phone (2026-11-23)

Chosen: the row of dots under the tour is gone. The scroll is the only control. The words and the phone each have their own half of the stage: the phone moves to one side (at 50% of the half-width, and no larger than 1.35 times its size), and the title and text take the other side. On a narrow screen the phone is in the middle and smaller, with the title above it and the text below. The words show while the phone rests, go as soon as it moves, and return a moment after it has arrived.

Why: you said the dots were not wanted, and that the words and the phone overlapped too much on a phone and on a computer. The overlap had two causes: the phone was too close to the words at rest, and the words stayed on screen while the phone flew across them.

Details that matter:
- On a computer the title is at most 36% of the width wide and the phone's half starts at about 60%, so they have a gap. The step with the large phone (reading) moves it to the right half too, and no longer covers the title.
- On a phone the phone is 40 to 45% of the height. The title is in the top 20% and the text in the bottom 20%.
- Out is instant and in has a 0.4 s delay, so a visitor never sees the words and the phone at the same place.

Rejected: keeping the giant words behind the phone (it looked deep but hid the words), and fading the words in step with the scroll (the phone rests at one exact scroll position because of snapping, so a scroll-linked fade was not finished when it rested).

Trade-off: the text is smaller than before, and the phone is smaller on a phone. The page reads clearly at the cost of some drama.

## The phone zooms through each step, and the page ends white (2026-11-23)

Chosen: between two steps the phone no longer just turns to the next side. In the middle of each move it goes to the centre, faces front and grows until its screen covers the whole stage. It shows the part of the screen that matters for the next step (the `FOCUS` list), swaps to the next screen at the biggest point, then shrinks and settles at its next pose. The page colour follows the scroll on `html` and `body`, and in the last hold it fades from the last step's colour to the page's white. The tour ends on plain white.

Why: you said turning the phone was not enough, and asked for moves that fill the screen. You also said the ending must be white and the colour must belong to the whole page, not a box.

Details that matter:
- `coverScale()` in `phone-scene.ts` gives the size at which the screen covers the stage. `focusY()` slides the screen up or down to the wanted part, but never further than the spare height of the screen, so no white strip shows at the edge.
- The move uses a sine curve (`bump`): 0 at rest, 1 in the middle. Position, turn and tilt are multiplied by `1 - bump`, and the size goes towards the cover size by `bump`.
- `HOLD` is 0.4 of a step (it was 0.5) and the springs answer in 0.38 s, so the move feels quicker.
- The white fade uses the unclamped scroll (`scrolled`), because the clamped value stops at the last step and the fade would never start. This was a real bug found while testing.

Rejected: a zoom that only scales (it kept the side pose and the screen crossed the words), and a separate full-screen overlay (it would need a second copy of every screen).

Trade-off: the phone shows only a slice of the screen at the peak. The peak lasts a moment, so this reads as a zoom and not as a crop.

## The zoom-through is gone: one smooth move, a big phone (2026-11-23)

Chosen: the zoom in and then out on every step is removed. Each step now has a large phone (1.5 to 1.8 times its first size on a wide screen) on one side, and the phone moves to the next pose in one smooth turn. The words show 0.12 of a step before the phone rests and come in after only 0.1 s. `HOLD` is 0.5, so the phone rests for half of each step. The page colour still follows the scroll, and the tour still ends on plain white.

Why: you said the zoom in and out looked broken, the text came and went, and the words were missing most of the time. Two things caused the missing words: the zoom made the move long, and the words came in 0.4 s late and left early. You asked for a simple zoom and then the text.

Rejected: zooming only on two steps (more code, and the page would feel uneven), and keeping the zoom with a softer curve (it was still in and out).

Trade-off: the phone is big but never fills the whole window with its screen, so the effect is calmer than a full zoom.

## The stage follows the visible height, and the phone is bigger on a phone (2026-11-23)

Chosen: the stage is `h-dvh` (the height you can see now), not `h-svh` (the height with the browser bars out). On a phone the phone is about 1.05 times its first size (it was 0.78), and the flat placeholder phone never grows past its first size.

Why: in a phone browser the bars slide away as you scroll, so the visible area is taller than the `svh` height. The stage stayed short and left a white gap under the text. The placeholder was also scaled like the 3D phone and ran into the words.

Trade-off: when the bars move, the stage changes height and the 3D phone fits itself again. That is a small shift, and it is better than an empty gap.

## On a narrow screen the phone is sized to the room, and the placeholder sits under the words (2026-11-23)

Chosen: on a narrow screen each step's phone is sized to 60% of the stage height, worked out from the scene (`0.6 / heightFraction()` in `update()`), not set as a fixed scale. The flat placeholder phone is put just under the opening words, the same way the 3D phone is, using the `--fy` variable.

Why: you sent screenshots from a real phone. The phone was taller than the room between the title and the words, so it covered both. The placeholder also sat on top of the "Free. iPhone needs iOS 26..." line.

Trade-off: the phone is a little smaller on a tall screen than a fixed scale would make it, but it never covers the words, on any height.

## The phone loads lighter, with the same picture (2026-11-23)

Chosen: three changes, and no change to what you see. (1) The 3D phone asks for the normal graphics card, not the high-power one (it was `powerPreference: "high-performance"`). (2) The six screen pictures reach the graphics card one after the other, and each goes up as soon as it arrives, so the first frame never waits for six big uploads. A screen that has not arrived yet is the dark of the phone, not a white plane. (3) The flat placeholder asks only for the picture on show and the next one.

Why: you said the phone felt heavy. We measured first. The 3D code is about 144 kB gzipped in the production build and the shape has a few thousand triangles, so those are small. What was heavy was the start: every picture was fetched twice and sent to the graphics card in the first frame, and the high-power card cost battery on laptops.

Left alone on purpose: the picture size (924 by 2160), mipmaps, 2x pixel ratio and antialiasing. Cutting any of them would make the phone look worse. Six pictures still take about 8 MB each in graphics memory. Going lower needs compressed textures (a new dependency) or smaller pictures, and I did not do either without asking.

## Half-size pictures for narrow screens (2026-11-23)

Chosen: each screen picture now also exists at 462 by 1080 (`public/phone/*-m.webp`, made from the 924 by 2160 file with Lanczos and `cwebp -q 90 -sharp_yuv`). A screen narrower than 768 px loads those for the 3D phone, so each picture takes about 2 MB in graphics memory, not 8 MB (about 12 MB in all, not 48 MB). The flat placeholder uses `srcSet`, so it always takes the small file, and its images are removed once the 3D phone is on.

Why: webp helps the download, not the graphics memory, because the graphics card holds every picture as plain pixels. The only way to use less memory is fewer pixels. On a narrow screen the phone is about 450 CSS pixels tall (up to 900 device pixels), and the graphics card already read the 1080 high level of the picture there, so the half-size file looks the same.

Kept at full size: wide screens. A big phone on a retina laptop needs the 2160 pixels.

Rejected: compressed textures (KTX2). They cut memory too, but need an encoder step and the Basis decoder files, and the 4 by 4 block loss would show on small text in the screens.

## The first phone follows the opening words (2026-11-23)

Chosen: the page now watches the size of the opening (`ResizeObserver` on the hero, and `document.fonts.ready`) and puts the phone again whenever it changes. The gap between the last line of the opening and the top of the phone is 32 px (it was 24).

Why: you sent a screenshot where the phone sat on the line "Free. iPhone needs iOS 26...". The phone was placed once, from the size of the opening at that moment. When the fonts arrived, the lines changed size and the phone stayed where it was.

Trade-off: a little more work on each resize of the opening, which only happens a few times when the page loads.

## Search on the phone: the crash, Done, and the Home icon (2026-11-24)

**The crash.** Chosen: in `GlobalSearchView.swift` the source task now keeps the search result in a variable (`let found = try await ...`) and returns it on the next line. Before, the `try await` sat inside the returned value (`return (id, .done(try await engine.search(...).items), nil)`). The same change is in `BooksBrowseView.swift` (catalogue search).

Why: a TestFlight build on an iPhone 17 Pro (iOS 27.2.1) stopped with "pure virtual function called" inside Apple's task code. The crashing thread had no app code on it, so the report did not say where. We built a Release version with logs and ran it on the phone. It crashed every time (three runs, same report): four sources started, none ever reported back, the search ended in under a second, then the app aborted. With the result kept in a variable it did not crash (four runs, including one search while another had run before). The debug build on the simulator never crashed, so only a Release build on the phone shows it.

Honest limit: we do not know the exact cause. Our best guess is that the Release compiler handles `try await` inside a returned tuple wrongly, so the group ends while child tasks still run. The fix matches the evidence, but it is not proven. `Feed.swift` has a similar line (`await Result { ... }` inside a returned tuple) that we did not change, because it has not crashed.

Rejected: changing `for await ... where` into a plain `guard` (we tried it, the crash stayed, so it was not the cause; the loop is back to the original). Replacing the task group with one `Task` per source (more code, and the group's wait and cancel would be lost). A version of the same fix is not needed on Android: the crash is in Swift's runtime.

**Done in a search field.** Chosen: the "Done" button inside the field now does what the keyboard's Search key does: it closes the keyboard and searches (`AkiInput.swift`, `AkiInput.kt`). In a password or email field it only closes the keyboard.

Why: it used to only close the keyboard, so people typed a word, pressed Done, and nothing happened. That was on purpose (a way out without a search), but it is not what anyone expects from the button next to a search field.

Trade-off: there is no longer a button that closes the keyboard without searching. On iPhone, scrolling the page still closes it (`scrollDismissesKeyboard`). We did not check how Android does it.

**Tapping the Home icon again.** Chosen: when Home is already open and has something to undo (typed text, a search, filters, or a series opened from it), tapping the Home icon clears all of it and shows the dashboard from the top. A clean Home is left alone.

On iPhone the Home screen is made again with a new identity (`.id(model.homeResets)` in `AkiMangaApp.swift`). That clears every `@State`, and closes any series page, because the whole stack goes. `HomeView` tells the model if it is "dirty" (`model.homeDirty`), and the tab bar only counts a tap when it is. On Android the state lives in `DiscoverModel`, so it is cleared in place (`DiscoverModel.goHome`), the pushed screens are closed (`Router.clear`), and the list scrolls to the top.

Why only when dirty: the first version made the screen again on every tap. On a clean dashboard that reloaded the lists and the screen flickered.

Rejected: a navigation path just for Home (more code, and `MangaStack` is shared with the Manga hub). Resetting the chosen source to "All sources" (the source you picked stays, as it does after a relaunch).

Trade-off: on iPhone, "a series covers the screen" is known from `onAppear` and `onDisappear` of the Home screen. This was not tried on a phone with a series open at the time of writing.

## Asian drama title and source matching (2026-11-25)

Chosen. Cinemeta remains the first series catalog. When a title has one name, Akidev asks TVmaze for the same IMDb id or TV database id. It adds at most two TVmaze names to the release search. TVmaze also supplies country and language data.

Chosen. Akidev adds two fallback Nyaa live-action sources. Category `4_1` and category `4_4` each search once per title. The engine asks them only when the normal sources find nothing worth opening. The fallback search has a longer time limit.

Chosen. Release matching accepts Korean, Chinese, Thai, Mandarin, and Cantonese language tokens. It also accepts Korean `제N회` and Japanese `第N回` episode forms.

Chosen. A year in brackets no longer makes a series pack impossible to inspect. Akidev puts these packs last. The pack year must match the series year. The torrent or debrid file list must still prove the episode number.

Chosen. Akidev applies a strict country filter only when TVmaze finds more than one same-name title from the same year. An ambiguous title must have a country token in the release name. A foreign native alias cannot bypass this filter. This stops the US The Gifted from answering a request for the Thai The Gifted.

Chosen. A host rate-limit wait has its own time limit. It does not reduce the time allowed for the HTTP request.

Why. The old search used one English title. It had no live-action Asian source. It treated every year-bearing pack as a film. It also accepted a same-name show from another country.

Turned down. A hardcoded alias list. It would become stale. A blanket language filter would hide valid packs that do not name their language. Private trackers need accounts that this work does not have.

Costs. A series detail can add one TVmaze search and detail request. The limit is two seconds. Nyaa can rate-limit a busy host. An ambiguous title with no correct country evidence shows no source instead of a wrong show.

## Languages, countries and fallback sites are data again (2026-11-25)

Chosen. The sources document has three new parts. `languages` holds the codes, names, release words, short tags and country names. `aliases` says which provider gives a title's other names and which catalogue is searched when nothing was found. The `prowlarr` indexer has a `prowlarr` block with the sites to set up and the category range of each kind.

Why. The Asian drama work (see the entry above) put four countries and a list of language words into `releases.rs`, the name `tvmaze` and the anime catalogue into `stream.rs`, and Prowlarr category numbers into `fallback.rs`. A new country or site then needed a build. Now it needs a publish.

How. `languages.rs` is the one place that reads the list: the subtitle sources, the country filter and the three release patterns all use it. The patterns that name languages are built from the document in use and kept until the document changes. `subtitles.rs` no longer has its own table. The server reads the category range with `sources::prowlarr()`, and the deploy script reads the site list from the published document.

Turned down. A second language table only for ranking: two lists would drift. Putting the ranking rules themselves in the document: they are engine behaviour and the README says so. Only their words moved.

Costs. A document without these parts uses the copy built into the app, so a server or app can ship before the publish, but the new words only reach users with the publish. Old apps ignore the new fields and keep their built-in words. The country words and the Prowlarr sites in the live document must be published before the deploy script can sync them. Words in a `languages` entry must be lower case letters and digits, so a pattern can never be broken by the document.

## Sources and the launch film leave this repo (2026-11-26)

**Chosen.** The plugin sources (`content/plugins`), the publish and tracker scripts (`content/sources`), the daily
`refresh-trackers.yml` workflow and the launch film (`content/manga/film`) were removed. `sources.json` is still
downloaded by `crates/core/build.rs`, now to `crates/core/sources.json` (git-ignored). The phone landing page keeps the
pictures that the film made.

**Why.** The sources and plugins belong to the `akidev-sources` repo, and the film was a one-time job. `content/` is for
what both phone apps share.

**Trade-off.** Nothing here refreshes the trackers each day or signs a publish any more. The built plugin files are in the
sources repo, but the plugins' Rust source is only in this repo's git history, before this commit.

## One copy and one set of tokens for both phone apps (2026-11-26)

**Chosen.** The words and the design tokens of the iPhone and Android apps live in `content/manga/`: `tokens.json` and one
`copy/<area>.json` per area of the app. `content/manga/generate.py` writes typed constants from them: `Copy.Home.title`
in Swift (`App/UI/Generated/Copy.swift`, `TokenValues.swift`) and in Kotlin (`AkiCopy.kt`, `AkiTokenValues.kt`). The generated files are
committed. `generate.py --check` and `check-copy.sh` run at the start of both release scripts.

**Why.** The two apps said the same things in two places, so a fix or a new word had to be made twice. One source also lets
the store text and the apps share words later.

**Turned down.** Native string files (`Localizable.xcstrings`, `strings.xml`): translation-ready, but every call site changes,
placeholders differ between the platforms and plurals need extra rules. The app is English only. Moving to native files later
is a change inside `generate.py` and one call-site pattern.

**Trade-off.** There is no translation support today. Plurals are English only (`one` and `other`). Where the two apps used
different words for the same thing, the owner chose one text for both (same day, commit "Make the iPhone and Android copy the
same"). Only three things differ on purpose: the reading font names (each platform has its own fonts), the 18+ footer in
Settings (`contentFooterNoSwitch` and `contentFooterWithSwitch`: Android has a switch, the iPhone has none) and the Android-only
font credit (`aboutFontCredit`). A few places in the code still compare against English text (`said.endsWith("is in your library.")` in `AppModel.kt`,
`contains("could not reach")` in `ShareModel.kt`): they break silently if that copy changes.


## The Android TV app (2026-11-26)

**Chosen.** A new app, `apps/tv-android` (Kotlin, Compose for TV, Media3 ExoPlayer), with its own small Rust crate,
`crates/tv-ffi` (library `akitv`), over `akidev-core`. It is the streaming product on a TV, and nothing from the manga
crates is in it. The Rust engine runs inside the app: there is no server to run. The viewer types their TorBox key in
Settings. The key stays in the app's private storage and goes only to TorBox. The engine asks TorBox for a link and the
player reads the link directly, so nothing is written to the disk.

**Why.** The first TV we tested (KTC Lumio Vision) is Android 14 but 32-bit only (`armeabi-v7a`). The Rust core builds for
it with no change, so the same search, catalogue and ranking code runs on the TV. The screens are new because the desktop
screens are gpui and cannot run on Android. They follow `design/DESIGN_PLAN.md`: same colours, same fonts (Shippori
Mincho for titles, Hanken Grotesk for the rest), amber only for focus and progress.

**Turned down.**
- Turning on the `streaming` feature of core for Android. It pulls in `librqbit`, which needs OpenSSL, and it would put a
  torrent engine on the TV that we never start. Instead `stream.rs` was split: `plan` (title to ranked releases) is now a
  free function that works without the engine, and only the engine parts stay behind `streaming`.
- Moving `apps/server/src/sources/debrid.rs` into core now. The TV has a small TorBox client of its own
  (`crates/tv-ffi/src/torbox.rs`). It copies the server's order of steps. Two copies is the price. Merging them is the
  next clean-up.
- A server on the viewer's computer. It would need the computer to be on.

**Trade-offs.**
- Only releases TorBox already holds are played (`add_only_if_cached`). A title that is not cached shows "TorBox does not
  hold a copy of this yet."
- The TV tries the releases the other apps hold back (HEVC, AV1) after the usual ones, because its chip decodes them.
  It has no DTS or TrueHD decoder, so a release with only those can play without sound. Not handled yet.
- The link carries the key, so it is asked for again on each play, never stored, and the Rust crate never logs it.
- A debug build (and only a debug build) reads `files/torbox.key` once so a test can set the key. A viewer types it in Settings.

## The TV home: top bar and a hero that follows focus (2026-11-26)

**Chosen.** Home has a glass pill bar on top (Home, Films, Series, Anime in the middle; Search and Settings at the right) and
one hero that shows the title the remote is on: backdrop, name, a line of facts, two lines of story, and the buttons. A film
has Play (warm white) and More info. A series or anime has one button, Episodes, because it cannot play without an episode.
The tabs filter the home rows by kind (each row carries its kind), so they make no new network call. The story is not in the
catalogue lists, so the hero asks for the title's page 0.4 seconds after the remote rests on it.

**Why.** Netflix and Apple TV use a top bar and it gives the rows the full width. A hero that follows focus (Plex, Stremio
Kai) means one big picture always names the title you are on, so the poster names under the tiles are gone. Research and
sources are in `design/TV_PLAN.md`.

**Turned down.** A left icon rail (Hotstar, MovieBox): it takes width from every row. A "Play" button on a series that
secretly opens the title page: it says one thing and does another.

**Trade-offs.**
- The image loader (`MainActivity`) allows 16 downloads per host. The default is 5, and all posters and backdrops come from one
  host, so the hero's backdrop waited about 30 seconds behind the posters on the TV. Now it takes about 1.5 seconds.
- Each focus change can start one story request after 0.4 seconds. Fast scrolling does not.
- The hero is a fixed 204 dp tall, so on a 540 dp screen the first row is fully visible and the second row's title peeks in.

## The TV player, history and key storage (2026-11-26)

**Chosen.**
- **Key.** Encrypted with AES-GCM using a key kept in the Android Keystore (`Key.kt`), in the app's private storage. If a TV cannot do
  that, Settings says so and the key is not saved. Nothing falls back to plain text.
- **History.** One JSON list in private storage (`History.kt`), at most 300 entries, one per film or episode. Past 90 % counts as seen.
  Continue watching is derived from it (one card per title). No database: it is small and read as a whole.
- **Player.** Media3 ExoPlayer with our own overlay. Audio tracks and subtitle tracks use its track selection. A subtitle from outside
  the file is fetched by core as WebVTT, saved in the cache and added by loading the same video again at the same place.
- **A copy that fails.** "Try another copy" asks the engine again with the failed release's hash in a `skip` list. The list lives only
  as long as the screen.
- **DTS and TrueHD.** Releases with only those sound go last in the list, because the TV has no decoder for them (checked: the decoder
  list of the Lumio Vision has AC3, EAC3 and AC4 but not DTS or TrueHD).
- **Release build.** R8 shrinks it (11 MB). JNA and the generated `uniffi` classes are kept by name because they are found by
  reflection. It is signed with the same upload key as the manga app when `~/.akidev-keys` exists.

**Turned down.**
- A pairing page so a phone can type the key: a small web server in the app for a job the Android TV Remote app already does.
- Plain `SharedPreferences` for the key: private to the app, but readable on a rooted TV or a backup. Backups are off, yet the
  encrypted form costs about 40 lines.
- Showing the file name or the release name in the player: it would be the one place a link or a release title could reach a screen.

**Trade-offs.**
- Picking a subtitle from outside restarts the stream for a moment (same place).
- Subtitles use a fixed look (white, black edge, the app's font, 22 sp), not the TV's caption setting: the TV's own style made the
  text unreadable in a test.
- The preferred subtitle language is the TV's language. The viewer's choice is not remembered between plays.

## Icons first, text only when the icon is not enough (2026-11-26)

**Chosen.** The same Solar icon set as the phone apps, written to the TV by `content/manga/fetch-icons.py --tv` (30 icons, the list
`TV_USES`; the phone apps' icons are not touched by that option). The top bar is only icons. The name of one opens beside it while the
remote is on it. The shown tab has the filled icon and the amber line. Buttons are icons too: Play, More info, Search, Back, Try again,
the subtitles and next-episode buttons in the player. A text stays where it carries information the icon cannot (the episode and the time
on the Play button, an episode name, the story). A spinner (the refresh icon, turning) says "working", a warning icon heads every
failure card, a check icon marks the chosen track and a seen episode.

**Why.** A TV is read from a sofa: an icon is read faster than a word, and the text of every button took room from the pictures.

**Trade-off.** An icon alone must be understood. Where it is not (the list icon for Episodes, the check for "Save and check") the text
stays (`labelAlways`).

## Why the TV app was slow, and what fixed it (2026-11-26)

Measured on the KTC Lumio Vision (3 weak CPU cores, a PowerVR BXE-4-32 graphics chip, a 4K panel fed 1080p) with a release build and
`apps/tv-android/scripts/bench.sh`. The system's own frame numbers (`dumpsys gfxinfo`) and a system trace (Perfetto) pointed to the cause;
each guess was tried on its own and kept only if the number moved.

| What | Before | After |
|---|---|---|
| Median frame while scrolling Home | 61 ms | 14 ms |
| Frames that missed their time | 47 % | 20 % |
| 90th percentile frame | 93 ms | 34 ms |
| Home rows on screen (second launch on) | 2.1 to 4.7 s | 0.92 to 1.03 s |
| First frame after launch | 410 ms | 420 to 490 ms (the same) |
| Find a copy after pressing Play | 5.4 s | 3.1 s |

**The big one: two full-screen fades.** The picture behind the hero had two gradients as large as the screen, one over the other, blended
in every frame. On this graphics chip that alone took a frame from 10 ms to 61 ms (tested by switching each part off: no backdrop 10 ms,
picture alone 11 ms, fades alone 61 ms; the rows and the posters made no difference). The fade is now one small picture (96 by 54 pixels,
made once) stretched over the screen: the same look at 14 ms.

**Catalogue answers kept on disk.** Core already could (`providers::keep_answers_in`, the desktop and the server use it) but the TV
never turned it on, so each launch waited for ten rows from the network (1.5 to 4 s). Now the second launch shows the rows of the first
in about 290 ms and refreshes them in the background. The very first launch still takes about 3.4 s.

**The search for releases starts when the title page opens** (`prepare_stream`), so it is answered (core keeps it) when Play is pressed:
from 1.5 to 2.6 s to about 0.5 s.

**Tried and not kept.** Fading between two backdrops (no gain when removed), holding the hero back until the remote rests (kept for
the picture churn, but no gain in the number), replacing the TV library's `Surface` with a plain box (57 ms against 65: kept, it is
simpler and cheaper), compiling the app ahead of time (950 to 760 ms to rows on screen, so a baseline profile would gain at most
about 190 ms: not worth a profile project), starting to play after 1 s buffered instead of 2.5 s (no gain; the network varied more).

**Not solved: the start of the video.** After the copy is found, the player needs 10 to 12 more seconds to show the first picture. A
trace of the bytes shows about 3 s with no data (opening the connection on the TV), then about 40 MB read before it is ready, at about
5 MB/s: the big files carry a lot to read before the first picture. It is the same for the first test on this TV, so it is not new.
Ideas not tried: the OkHttp data source with a connection opened early, and preferring releases with smaller headers.

**The TV's accessibility service** ("Home button" of the TV maker) is switched on for every app, so Compose keeps its accessibility
tree in step on every frame (about 10 % of the main thread). That is the TV's setting.

## Nothing moves: fixed places for everything (2026-11-26)

**Chosen.** Every screen gives each thing a place of fixed size, and what is still loading is drawn as a quiet shape in that place.
- **Home.** The hero has four slots of fixed height (name 50 dp, facts 22, story two lines 52, buttons 48). A title with no story or no
  facts leaves the slot empty and the buttons stay where they are. While the rows load, the screen shows the real top bar and shapes
  with the size of the hero and of two rows (`HomeScreen`, `placeholder`), not a card that is replaced later.
- **Title page.** It opens at once with the name, the facts and the picture of the card the viewer opened (`Screen.Detail` carries the
  `Title`). Story (4 lines), main button, seasons and episodes each have a slot of fixed size with a shape in it until the page has loaded.
- **Buttons and the bar.** A button with an icon never grows. Its name floats in a small tip under (or over) it while the remote is on
  it (`Tip`, drawn over the screen and taking no room). Before, the label opened inside the button and pushed its neighbours aside, which
  was the sudden jump when moving the cursor. The shown tab is the bright filled icon; the underline is gone.
- **Text lines.** Every text style has a fixed line height (`Theme.kt`), so a line takes the same room whatever it says; the skeleton
  and the real text are the same height.
- **Search and Settings.** The message line (searching, nothing found, failed, key check) has its own slot.
- **Motion.** Pictures fade in when they arrive, the hero text cross-fades in its fixed slot, the tip fades and scales in, the player's bars
  fade, and its panel slides in from the right. None of these changes any size.

**Turned down.** Letting a label grow inside the button but reserving its width: it wastes room beside every icon.

## Pictures and stories that did not appear (2026-11-26)

**Cause (stories).** The home lists carry no story, so the hero asked for the title's page each time the remote rested on a card. AniList
answers 30 requests a minute; scrolling an anime row used more, and the refused answers left the story empty for some titles. The desktop
asks only for the title that is open. Now `Story.of` asks for one at a time, at least 2.1 s apart, and keeps the answers.

**Pictures.** A fresh run loaded every picture on the TV, so the failures need a condition. Three guards: the image client has longer
timeouts (15 s connect, 30 s read) and asks again once after 1.5 s (`RetryOnce`); a backdrop that cannot be loaded shows the poster instead;
a tile that cannot load shows the title's name.

## The TV follows the same definitions as the web and the desktop (2026-11-26)

The TV already used the same live signed document (`sources::keep_fresh` downloads it at start and every 6 hours, as the desktop and the
server do). What was fixed here: the tabs were four fixed ones, and the screens were asked for once at start, so a tab or row someone added
to the definitions did not show until the next launch. Now the tabs come from the definitions (`tabs()`: their order and names; an unknown
kind gets a neutral icon) and the app checks `sources_version()` every 20 seconds; when newer definitions have been downloaded it asks for the
rows again.

## The start of the video (2026-11-26)

Measured on the TV: a film is ready 3 to 4 s after the player starts, an anime fansub release 9 to 10 s (it has to read a lot of embedded
data before the first picture; about 40 MB at about 5 MB/s). So the player is not slow in itself: the file is. Using the OkHttp data source
for the video (the same client family as the pictures) cut about 1.3 s. Starting to play after 1 s of buffer instead of 2.5 s gave nothing.
Not tried: preferring releases with smaller headers.

## Why pictures were slow: a dead IPv6 address (2026-11-26)

Timed on the TV (a log of each picture's time and where it came from): pictures from `images.metahub.space` and `live.metahub.space` took
15.5 seconds each, and 15 seconds was the connect timeout of the image client. The host gives an IPv6 address that does not work on this
kind of home network, and the client waited the whole timeout on it before trying the IPv4 one (then the retry was instant). Now the
clients try IPv4 addresses first and wait at most 8 seconds (`HttpClient`, for the pictures and the video).

| Picture | Before | After |
|---|---|---|
| metahub poster, from the network | 15.5 s | 0.6 s |
| AniList poster, from the network | 1.6 s | 0.25 s |
| First poster on screen, cold start | 9.8 s | 3.1 s |

## Motion (2026-11-26)

Taking out the buttons that grew in place (to stop layout jumps) had taken most of the motion with them, and tabs and screens simply cut.
Now: a screen that opens slides in a little from the right while the old one fades, and Back reverses it (`AnimatedContent` in
`MainActivity`); switching tab cross-fades the hero and rows while the bar stays; a highlight glides under the shown tab and its
icon cross-fades from the outline to the filled one; the focus ring fades in and out and the grow is a soft spring; shapes fade into the
rows, the story, the button and the episodes when they arrive; the player's bars fade and its panel slides in. All of it is fades, slides
and scale: none changes the size of anything. The TV's own animation setting (here 0.5, set by the maker) halves every Compose animation, so screens and tabs felt like cuts
(a tab change measured 0.27 s against 0.37 s at 1.0 by recording the screen). `Motion.kt` divides each duration by that factor, so
the times written in code are the times people see; a setting of 0 still turns animation off. All curves are ease-out
(`0.2, 0, 0, 1`) with no bounce, and a press scales to 0.97. Pictures from `http://` addresses are upgraded to `https://`
(`UpgradeToHttps`); new providers need no new APK as long as their pictures are served over HTTPS.

## One bar for every place (2026-11-26)

Search and Settings used to be screens pushed over Home, so the bar vanished and going there was a cut. Now the bar lists the tabs,
then Search and Settings, in one pill, and it stays on screen. Picking one swaps the first screen of the stack (`pick` in
`MainActivity`), which cross-fades (340 ms in, 200 ms out) while the highlight glides to the new icon. Back on Search or Settings goes
to Home; Back on Home leaves. The bar is hidden on deeper screens (title page, player). Three fixes came with it: the floating `Tip`
had been widening its button while shown (so icons next to it shifted 20 dp; it now takes no room), the highlight is `Ink.Line` so it
can be seen, and after a pick the focus is put back on the chosen icon (swapping the screen had thrown it to Home). The search field
and the key field no longer grab focus by themselves: press Down from the bar.

The list on Home now keeps 48 dp under the row the remote is on (`roomBelow` in `Components.kt`, used for each row in `HomeScreen`). Before, a focused row only scrolled until its cards touched the bottom edge, so at the end of the list they looked cut off. `contentPadding` could not fix it, because scrolling to a focused card ignores it.

## Home: no buttons in the hero, rows move one at a time (2026-11-27)

Why the buttons went: pressing OK on a card already opens it, so "Episodes", "Play" and "More info" repeated what OK does. The hero now only names what is in focus: title, facts, two lines of story. That follows the shots on Dribbble and the Apple skill (the picture sets the mood, nothing extra on screen, one lit element: the focused card). Because the hero is 56 dp shorter, the list gets more room. The title also has more width (it was cut with "..." at 640 dp) and a little tighter letter spacing (-0.5 sp), as large text should have.

Rows now move by whole rows. When the remote lands on a card, the list scrolls until that card's row stands at the top, title included, and the next row's title peeks in below it. Before, the list scrolled only until the card touched the screen edge, so a row title was cut at the top and cards were cut at the bottom. How: `RowAtTop` (a `BringIntoViewSpec`) lines up the top of what is asked for with the top of the list, and `wholeRowInView` makes each row ask for its whole height, not just the card. Inside a row the old rule stays (`LeastToShow`). Tried first and dropped: calling `animateScrollToItem` from the card, because Compose's own scroll-to-focus cancelled it. The list has 96 dp of space at its end so the last row can also reach the top.

## Title page and player, same rules (2026-11-27)

These two screens had not been reviewed against the Dribbble shots, the Apple skill, better-ui and better-layout. Fixed:

- Title page: the title has the whole width (a long name was cut at 640 dp; the story keeps 640 dp for a readable line). The main button always shows its words ("Play", "Episode 3 · 12:40"), not just an icon. Only the main button is filled: the season buttons were filled too, so two things looked like "the" button. Seasons now show only when there is more than one (outlined = chosen, plain = not), and a heading "Episodes" always shows. An episode card says "EPISODE" over its number, so it no longer looks like an empty box.
- Player panel: each group has a heading with words ("AUDIO", "SUBTITLES"), not only an icon. The choice in use has an amber tick and a raised background; before, it was a filled white bar, which fought with the focus ring. Subtitles from outside show only their language (a second one in the same language gets a number), not the release's file name. The time under the bar is brighter, for contrast over the picture.
- Not changed: the player bars and the pause icon (already quiet), and episode pictures (the catalogues give none, so the cards stay text only).

## Choosing the source in the player (2026-11-27)

Before, the app picked one copy by itself and the viewer could only press "Try another copy" after a failure. Now the player's panel (button "Options") has a third section, SOURCE, under Audio and Subtitles. Each line is what tells copies apart: "1080p  ·  H.264  ·  1.7 GB" (and "No sound on this TV" for DTS or TrueHD copies); two that look alike get a number. The copy in use has the amber tick.

How: `sources(id, key)` in `crates/tv-ffi/src/lib.rs` runs the same steps as `find_stream` (the releases, then which ones TorBox holds and that have a file for this film or episode) and returns up to 10, best first. `find_stream_of(id, key, hash)` plays exactly one of them. The steps they share are in `candidates()` and `Candidates::has_file()`. The list is asked for only when the panel opens (it costs calls to TorBox, about 1 to 1.6 s), and only once per film or episode. Picking one saves the place, finds that copy, and the player starts again from the saved place (about 3 s to a link, then the video's own start). Subtitles from outside are now at most 6 lines, so the source section is not far below them.

## Speed, second pass (2026-11-27)

Measured on the TV (release build, `apps/tv-android/scripts/bench.sh`), before and after each change. The point: find what really costs time, change that, and keep a change only if the number moves.

| What | Before | After | Change |
|---|---|---|---|
| Warm start: first frame | 465 ms | 335 ms | baseline profile |
| Warm start: rows on screen | 1,020 ms | 550 ms | baseline profile |
| Cold start (no cache): first row on screen | 3.5 to 4.1 s | 1.5 to 2.0 s | rows one by one, first 3 first |
| Scrolling: janky frames | 6.9% (p99 125 ms) | about 2.2% (p99 55 to 65 ms) | baseline profile |
| Java heap, after 8 rounds of scrolling | 8 to 13 MB, no growth | same | (no leak found) |

**Baseline profile (the biggest one).** The TV has three slow cores. Without a profile the system compiles the app's code while the viewer uses it (the trace showed the JIT thread using 515 ms of CPU in the first seconds, and "lock contention on the JIT code cache" inside slow frames). `app/src/main/baseline-prof.txt` lists what to compile ahead of time: the app, the engine bindings, Compose, the image loader, the network and the player. Play applies it at install. A copy put on the TV with adb applies it on the first run, and the system compiles it later, so after `adb install` run once: `adb shell cmd package compile -m speed-profile -f live.akidev.tv`. (Compiling everything with `-m speed` gave the same gain, so the profile reaches the limit.)

**Home rows one by one.** Before, `home()` fetched all 10 rows (200 titles) together and showed nothing until the slowest was back. Now `home_rows()` gives the names from the definitions at once and `home_row(i)` gives one row. The app asks 3 at a time, in order, and a row is shown only when every row before it has an answer, so a late row never pushes the others down. Skeleton rows show for the rest. A failed row is left out; all failed shows the "Try again" card.

**Old content shows at once.** The disk cache showed an answer only if it was under 24 hours old; past that, a start waited for the network as if the cache were empty. It now shows answers up to a week old and refreshes them in the background (they are fresh at the next start), and files are kept 8 days.

**Looked at and not a problem, or not worth it.**
- Memory: after scrolling, graphics memory is 170 to 200 MB (about 90 MB are the window's buffers, the rest the system's GPU texture cache, which it frees when memory is short; it peaked at 290 MB and fell back to 205 MB). Capping Coil's picture cache to 16 MB, storing posters at 2 bytes a pixel and decoding backdrops at about half size each changed nothing measurable, so none of them was kept.
- Garbage collection: 34 runs in 8 rounds of scrolling, the longest pause 95 microseconds.
- Cinemeta answers through a redirect (the first host answers 307 to another), which doubles the time of those requests (0.54 s against 0.27 s). The address is in the signed definitions and the target has another path layout, so it is left for the definitions' owner. Its catalogues also hold 50 titles with descriptions and cast (up to 111 KB) and there is no way to ask for fewer; the app uses 20.

## Search results (2026-11-27)

The TV keyboard closes itself when its search key is pressed (the app has no code that hides it). So the first result takes the focus when results arrive (`PosterCard(autofocus = ...)` in `SearchScreen.kt`) and the viewer can browse with the D-pad at once. The grid runs to the bottom of the screen with its own space at the end, and a poster with its name under it asks the list to scroll 56 dp past it (`roomForName` in `Components.kt`), so the last row's names are not cut off.

## Suggestions while typing (2026-11-27)

Like the desktop's search palette (250 ms pause, the newest word wins), but words only: after 450 ms without typing, and from 3 letters, the app asks `search()` for the word and shows up to 6 names in a row under the field (`SearchScreen.kt`, `MainActivity.kt`). The results grid does not change while typing; it changes when the viewer sends the search. OK on a suggestion puts it in the field and searches for it. The row shows only while the field differs from the last search, and it sits above the TV keyboard (which covers the lower half of the screen), in the same 48 dp slot as the messages, so nothing moves.

**Why not in the keyboard's own suggestion strip.** The suggestion strip belongs to the keyboard app and shows what its own dictionary offers (on this TV: "Frier, Frieren, Friers"). Android has no call for an app to add words to it. The only ways in are an Autofill service or a system spell-checker service: both are chosen by the viewer for the whole TV (not per app), the first is for saved logins and addresses, and TV keyboards do not draw inline autofill suggestions. So the app draws its own row.

## Definitions: stale while revalidating (2026-11-27)

This replaces how the TV used new definitions before (it swapped them in while the app ran and reloaded the rows, polling every 20 s).

- **At launch** the app uses the definitions it has: the copy saved by an earlier run (checked again against the signature), or else the built-in one. It does not wait for the network, and the tabs and rows never change under the viewer.
- **In the background** it asks `sources.akidev.live` at once, again every 6 hours, and again when the app comes back to the screen (not more than once a minute: `check_definitions`). A copy is used only if its signature is valid, its version is higher and it passes `validate` (unchanged). With `apply_updates_at_next_start()` (called by the TV's `start`) such a copy is only saved, and noted in `waiting_version()`. The same copy is not fetched again.
- **At the next launch** `load_saved` finds it and uses it.
- **The sign.** `definitions_waiting()` turns true when a copy is saved. The app then shows a small amber dot on the Settings icon, and Settings says "New sources are ready. They apply the next time the app opens." The app reads this every 5 s until it is true (a number in memory, no network). Nothing else changes on screen.
- The other apps (desktop, web, server) are not changed: they still use a new copy at once, because only the TV calls `apply_updates_at_next_start()`.
- The built-in copy stays as the safety net for a first start with no network (and for the tests of the other apps). It is the same copy the build downloads from the sources repository, so it is not edited by hand. Everything you add to the published sources reaches an installed TV without a release: it is fetched and saved, and used at the next start.

## Search field and the keyboard (2026-11-27)

- **The keyboard opens only on OK.** A text field takes the focus and opens the TV keyboard in one step, so the keyboard opened by itself whenever the remote passed over the field (for example going Up from the suggestions to the bar). `Field` in `Components.kt` is now two things: at rest a plain box (same look, ring when the remote is on it) and, after OK, the real text field with the keyboard. When the remote moves away it rests again. The suggestion row and the results still hold the remote as before. Going Up from a suggestion still passes over the field (now with the keyboard shut) on the way to the bar.
- **Typing no longer stutters while suggestions load.** The keyboard is another app on the same three slow cores. The engine now has 2 worker threads at a lower priority (nice 10, `lower_priority` in `crates/tv-ffi/src/lib.rs`), the suggestion call itself runs at background priority, and the pause before asking is 600 ms (was 450). Checked: the engine threads show nice 10 against -10 for the main thread. The stutter itself was not measured (no number for the keyboard), only judged by hand.

## Releasing the TV app and updating it from GitHub (2026-11-27)

**Making a release.** `fastlane release` (run in `apps/tv-android`, see `fastlane/Fastfile`). It checks the branch is `main` and clean, works out the version (the first release uses the version in `app/build.gradle.kts`; later ones bump the last `tv-android-v*` tag: `bump:patch` by default, or `bump:minor`, `bump:major`, `version:1.4.0`), builds the engine and the app, runs the unit tests and lint, checks the APK is signed, writes the new version into `build.gradle.kts`, commits it ("Release Akidev TV X"), pushes, and creates the GitHub release `tv-android-vX.Y.Z` with `AkidevTV-X.Y.Z.apk`, its SHA-256 and the notes. The notes are the subjects of the commits since the last release that touch `apps/tv-android`, `crates/tv-ffi`, `crates/core` or `design/TV_PLAN.md`. `fastlane release dry_run:true` does everything except commit, push and publish (it builds the APK and prints the notes); `fastlane notes` only prints the next version and the notes; `draft:true` makes the release a draft.
- Needs `GITHUB_API_TOKEN`: a token of the account that owns the repository (`dishant0406`) with contents write on it. Not `gh auth token`: `gh` here is logged in as the work account.
- Tags are `tv-android-v...` because the repository already has `desktop-mac-v...` and `desktop-windows-v...`.
- The version code goes up by one each release (Android refuses an update that does not have a higher one).

**Why GitHub releases for the check.** The repository is public, so the TV reads `api.github.com/repos/dishant0406/akidev/releases` with no token and no extra service (60 requests an hour per address; the app asks at most every 30 minutes). A private repository would need a token inside the app, so it would need another place for a small JSON file (the sources feed could carry one). `UPDATE_URL` in `app/build.gradle.kts` says where; tests can point it elsewhere with `-PupdateUrl`.

**In the app** (`Updates.kt`, `SettingsScreen.kt`, `MainActivity.kt`). Like the sources: the answer of the last check is read at once at the start, and the check runs in the background at the start and when the app comes back to the screen. The newest published release whose tag starts with `tv-android-v` and that holds an APK counts. When it is newer than the installed version, the amber dot shows on Settings (the same dot as for new sources) and Settings shows "Version X is ready." with "Download and install". The button streams the APK into Android's installer (`PackageInstaller` session), so no APK file is kept on the TV (there is nothing to delete afterwards), checks the SHA-256 when GitHub gives one, and Android shows its own "Do you want to update this app?" with Update and Cancel (Cancel has the focus: press Left, then OK). Android installs it only when it is signed with the same key as the installed app, so nothing else can replace the app.
- The first time, Android must allow this app to "Install unknown apps". The button opens that screen (Akidev TV is selected: press OK, then Back) and says "Allow this app to install updates, then press the button again."
- After the update Android closes the app and the TV shows its home screen: the viewer opens the app again. Opening it by itself is blocked (Android 14 logs "Background activity launch blocked", tried with a `MY_PACKAGE_REPLACED` receiver and removed); the only way round is the "display over other apps" permission, which asks more of the viewer than it saves.
- Problems (download failed, damaged file, the installer's own message) show in place of the sentence, with the button to try again.
- Tested on the TV against a local server that served a fake release list and a 1.0.1 APK: the sign, the sentence, the permission step, the progress ("Downloading 35%"), Android's dialog, and the new version installed (version code 2). The real GitHub release was not made.

**Two bugs this found.** A scroll wrapper on the Settings page swallowed the Down key from the bar (removed). While the key field was being edited, the Up key stayed in the field, so the remote could not leave upward (Up now moves on, like Down).

## TV Settings: the key can be shown, and the notices come last (2026-11-27)

The TorBox key field on the TV shows dots. A mistyped key was hard to find, so an eye button now sits beside the field. OK on it shows the key as text, and OK again hides it. It is a separate button, not part of the field, because the field keeps the Left and Right keys for its cursor while you edit. To reach the eye, leave the field first (Down, then Up, then Right).

The notices (new sources, a new app version) moved below the result of the key check. Before, their empty slots left a big hole between the text and the field, and pushed the result line off the bottom of the screen, where it was cut. Now nothing sits between the text and the field, and a notice that appears later only moves things below it. The icons "eye" and "eye-off" come from Solar through `content/manga/fetch-icons.py --tv`.

## TV: View all, filters, episodes that are not out yet, and a calmer focus (2026-11-27)

Five things the owner saw on the TV, fixed together because they share the same few files.

**Episodes: out or not.** Before, every episode looked playable, even ones that had not aired, and play failed for them. Now each episode has a `released` flag, worked out in Rust (`detail` in `crates/tv-ffi/src/lib.rs`), so the cards, the main button and the player's Next button all agree. The rule: an episode is out unless its air date is a real date after today, or (for an anime still airing) its number is the next one to air or later. A card that is not out is dimmed, shows a clock with its date ("4 DEC", or "SOON" when the date is not known), and OK does nothing. The header says "13 of 25 out" when some are not. The main button and Next skip them, and never pick them. The date rule moved from `stream.rs` into `calendar::is_future_date`, so the card and `find_stream` cannot disagree. `stream.rs` also refuses an anime episode from the next one on ("This episode has not aired yet.").
- **Why a new field on `Media`.** AniList gives the total episodes and, separately, the next episode to air. The old mapping folded them into one number, so the app could not tell which were out. `Media.next_episode` carries the second one (`#[serde(default)]`, so the cache on disk and old documents still read). It is mapped from `nextAiringEpisode.episode` by a new `next_episode` line in the anilist card of `sources.json`. An anime with no total (only the next episode known) still lists just the episodes that are out, as before, so nothing shows as "not out" there.
- **Publish order.** The new line must be in the published `sources.json` before the TV can use it from the network. An app with the old document just shows every episode as out, as before. Nothing breaks. Old apps ignore the unknown line (the structs do not reject unknown fields).
- **Alternative left out:** listing only the aired episodes for every anime. It hides the future episodes instead of marking them, and changes the count shown on every card.

**Back from the player lands where you were.** The title page used to leave the screen when the player opened, so its episode row started again at the beginning and the main button took the focus. Like the home rows, the app now keeps a `DetailState` for each title page that is on the way back (`DetailMemory` in `DetailScreen.kt`): the episodes' scroll, the season, and the episode the remote was on. The last answer for the title is kept too, so the row has its items at once and keeps its scroll while the page asks again. When you leave the title page for good, its memory is dropped, so the next visit starts at the top.

**The focus ring is not cut off.** The focused card grows 5 %, and the row clips what grows past its edge. The row scrolled the least that showed the card, which left the card flush with the edge, so its ring was cut. `LeastToShow` now keeps a 12 dp margin (`rememberLeastToShow`), and the search grid and the season buttons got room at their edges. Checked on the TV: the card at the right edge of a row shows its whole ring. Before this it was cut.

**View all, and Filters.** The last card of every home row is "View all". It opens `BrowseScreen.kt`: the heading, the sort buttons (Popular, Trending, ...), a genre row, a grid of six, and a "Show more" button under the last title, like the website. It starts with the row's own kind, sort and genre. A "Filters" button next to the top bar (Right from Settings) opens the same screen for the current tab, or for all three catalogues on Home. Several decisions:
- **One screen for both**, and the sorts and genres come from the definitions (`browse_options`), as on the website, so nothing is written in Kotlin.
- **All catalogues together** is the same merge the server does (`interleave` over each kind's page), in `browse` in `lib.rs`.
- **The screen keeps its own state** (`BrowseState`, inside the `Screen.Browse` on the stack): the filters, the pages loaded, the scroll and the title the remote was on. Back from a title lands on the same poster. A title that comes on two pages shows once (the order shifts between asks, and a repeated key would crash the list).
- **"Show more" stays in place while the next page loads** (its label says "Loading"). First it was swapped for a spinner, and the remote lost its focus and jumped to the sort row.
- **A filter change keeps the remote on the button** you pressed. Only the first visit puts the remote on the first poster.
- **Bug found while testing:** `titles.first()` on an empty list crashed the app when a genre was picked, because the grid's list can run before the screen switches to its loading view. It uses `firstOrNull` now.
- New Solar icons for this: "filters" and "more" (`content/manga/fetch-icons.py --tv`).

## TV: Browse uses the same bar as the rest of the app (2026-11-28)

The first Browse screen had two rows of text buttons (the orders, then the genres) and a square Filters button next to the top bar. It worked, but it looked like a different app. The owner said so. So it was drawn again.

**What was chosen.** Browse now has the same glass pill at the top as Home. Basically it is `TopBar` used a second time (`TopBar.kt`), with other items: one icon for each way to order the list (fire for Popular, a small chart for Trending, a star for Top rated, a calendar for Newest, the sort arrows for A-Z), then one Genre icon. The chosen order has the filled icon and the highlight glides to it, as a tab does. The name floats under the icon the remote is on.

**Why icons for the orders but a panel for the genres.** There are five orders and they are fixed, so each can have an icon (`sortIcon`, with a plain list icon for one a plugin brings). There are about twenty genres and they come from the definitions, so they cannot have icons. The Genre icon opens a panel at the right. It is the panel the player uses for audio and subtitles (`PanelLine` in `TracksPanel.kt`): a list, with an amber tick on the chosen one. An amber dot on the Genre icon says a genre is chosen, because amber is for state.

**The words stay.** Icons alone do not say what is chosen when the remote is down in the grid. So the right end of the band says it in two small lines, for example "TOP RATED" and "FANTASY". The left end says the catalogue ("Series", or "Browse" for all of them). The heading no longer copies the row name: "Trending Anime" was wrong the moment you picked Popular.

**Show more looks like the website.** Under the last title there is a hairline with "30 SHOWN" in the middle, then the "Show more" button, centred, with a down arrow. The website and the desktop app draw it the same way (`design/shots/web-load-more-after.jpg`). It is still a button you press, not an endless list, because that is what the owner asked for.

**Browse is in the main bar.** The square Filters button is gone. The main pill has a Browse icon (a grid) between the tabs and Search. It opens the list of the tab that is shown. From Home, Search or Settings it opens all catalogues. It does not become the "shown" tab: it opens a screen on top, and Back returns.

**Alternatives rejected.**
- A left rail of filters (Plex does this). We have no rail anywhere, and the design plan chose the top pill.
- Genre chips in a second row. That was the first build, and it is what looked bad: a long row of text that scrolls sideways.
- A poster-size "Show more" card as the last cell. It would look like the "View all" card, but the owner asked for the website's pattern.

**What it cost.** `TopBar` got three small options: `badge` (which item has the dot), `actions` (items that open something and are not "shown"), and `requesters` (so a screen can give the focus back to an item). `Heading` and `Line` of the player panel are now `PanelHeading` and `PanelLine`, shared.

**References looked at (Dribbble, Behance, Google Images, 2026-11-28).** tabii TV (Behance): text tabs and a list at the side, nothing else on the control line. Clipsee Android TV case study (Behance): a side panel with one tick for a single choice, and tabs in place of filter chips. Plex library view (Plex Support): one control line over the grid, and a list with ticks for sort and filter. "Movie Streaming App, Dark Mode Filter UI" (Dribbble, phone): genres as a group of their own, apart from sort. Entertainment Dashboard by Terabit (Dribbble): the filter is one icon beside the tabs. Vision Stream Smart TV (Dribbble): a single top line of navigation over the rows.

**Also fixed.** On a title page the season buttons (S1, S2...) were cut at the top and the bottom. The row was 48 dp and the buttons need 56 dp since they got room to grow. It is 56 dp now.

**The panel no longer pulls the remote back up (2026-11-28).** In the player panel (audio, subtitles, source), going down the list sometimes threw the focus back to the top. The reason: the first line asked for the focus every time it was made, and a lazy list makes a line again each time it scrolls back into view. Now the panel remembers that the focus was placed (`placed` in `TracksPanel`), and the first line asks only once, when the panel opens. The genre panel of Browse has the same rule. Checked in the player on the TV: 12 lines down, 8 up and 5 down again, and the focus stayed on the line the remote was on.


## Release dates and "Coming soon" (2026-11-28)

A viewer opened a film that was in the catalogue and got "no source". The app could not say why, because a card only had a year. Now every card has a real date, and the app uses it in three places.

**Chosen.** `Media` has a new field, `release_date` (`crates/core/src/model.rs`). It is text: `2027-01-09`, `2027-10` or `2027`, as exact as the catalogue is. Each provider card in `sources.json` (akidev-sources repo, version 52) maps it. AniList gives the date in three parts, so there is a new expression, `date`, that joins them (`Operation::Date` in `crates/core/src/definition.rs`, worked out in `crates/core/src/expression.rs`).

- **Why text and not a number.** Half of the upcoming anime on AniList have only a year, or a year and a month. A number would force us to invent a day. Text keeps what the catalogue really knows.
- **Why `date` gives a shorter date instead of nothing.** With no day it gives `2027-10`, with no month `2027`. "Coming October 2027" is more useful than no date at all.

**One rule for "not out yet", in core.** `Media::coming_soon(now)` returns the words to show, or `None` when the title is out. A title is not out when its `release_date` is after today (`calendar::is_upcoming`: a month or a year counts only when all of it is in the future), or when its status is `NOT_YET_RELEASED` (then the words are "Coming soon", because we have no date to trust). A full date that has passed always means out, even with that status: a stale status must not block a title on its release day. All three apps ask this one function, so they cannot disagree.

- The server sends the words as `coming_soon` on every card (`apps/server/src/dto.rs`), next to the raw `release_date`. The website only draws them. **Why:** the website would otherwise need its own date maths, and the server and the browser could land on different days.
- The TV bridge does the same on `Title` (`crates/tv-ffi/src/lib.rs`).
- The desktop app calls `coming_soon` itself, because it has core inside it.
- **Rejected:** each app comparing dates on its own. Three copies of one rule, in three languages.

**What a title that is not out does.** Play is refused in core (`validate_request_at` in `crates/core/src/stream.rs`): "This title is not out yet. Coming 27 January 2027." So no app can start a search for it, even from an old link. On the screens: the card's facts line shows the words in place of the year, Play is replaced by the words, a film's poster opens the title page and not the player, and the episode list is hidden (web, desktop) or dimmed (TV, where `released` is false for every episode).

**The film that started this.** It was not "coming soon". It opened in Japanese cinemas eight days before, so its date was in the past, and no copy exists until the home release. No catalogue we use knows a home release date. So there is a second, softer rule: `Media::recently_out(now)` is true for 120 days after a full release date. When nothing plays for such a title, `Plan::with_too_new_note` adds one sentence to the reason: "… This title came out on 20 November 2026, so it can be too new to have a source." It is added when no release is listed, and also when releases were found but none played. The second case is the real one for this film: the search finds two torrents of the game with the same name.

- **Why 120 days.** A film usually reaches home release two to four months after cinemas. It is a guess, in one constant.
- **Trade-off.** The message is only a hint. An old film with a wrong date, or a new series that really has no source, gets the same words.
- **Trade-off.** Kitsu dates are in UTC and can be one day early. Kitsu is only the mapper card, so no screen shows its date.
- **Trade-off.** Days are counted in UTC, like the episode air dates. Near midnight a title can turn "out" a few hours early or late for a viewer.
- **Trade-off.** The website gets the words from the server, and the answers are cached: a title page for 15 minutes and a list for 5 minutes, and each can be served stale for one more hour while it refreshes. So on release day the page can say "Coming" for a short time after midnight UTC. Play itself is never stale: core checks the date on each request.
- **Not done.** The catalogue lists still hide most upcoming titles (`drop` rules with `after_today` in `sources.json`, and the AniList `recent` sort). An upcoming title is found by search, by a link, or in a related row.

## The home page: a fixed order, and "Top 10" rows (2026-11-28)

The home page felt cluttered. It had ten rows, every row the same shape, and the type changed on every row: anime, film, series, anime, film... A viewer could not learn where to look.

**What I looked at first.** Netflix, Prime Video, JioHotstar, ZEE5, Apple TV, and Google's own TV design rules. Three things were the same everywhere. Each row has one idea. The personal row ("Continue watching") comes first. And one row type looks different from the rest: Netflix has "Top 10" with big numbers. Netflix also moved the facts of a title from the top of the screen to under the tile, because eyes had to travel ("gymnastics", in their own words). Our TV home already does the safe version of that: the focused row always sits right under the title facts, so I kept it.

**Chosen.** Rows keep one kind each, and they alternate between two looks.

- Core has a new row key, `style` (`RowStyle` in `crates/core/src/screens.rs`). `ranked` is a "Top 10": the first ten titles (`RANKED_LEN`), each with a big number beside the poster. No `style` means a plain row.
- The order is in the sources document, version 53: Top 10 anime now, New films, Top 10 series, New anime, Top 10 films, New series, then the genre rows (Action films, Romance anime, Drama series), then Top rated anime. Rows are named for what they hold, in one pattern.
- Every app draws a ranked row the same way: the server sends `style` and cuts to ten (`RowStyle::trim`, used by the server, the TV bridge and the desktop app), the website and the desktop app draw the number beside the tile, and the TV has `RankedCard`.

**Why a `style` key and not a new kind of row.** An old app ignores a key it does not know, so it draws a ranked row as a plain row and still works. Old apps refuse the whole document for a value they do not know. So I did not add a new sort value, and I checked version 53 with the checkers of `desktop-mac-v0.1.27`, `desktop-mac-v0.1.36`, `desktop-mac-v0.1.37`, `tv-android-v1.0.0` and `tv-android-v1.0.3`. All accept it.

**Why one kind per row.** Netflix's own Top 10 rows are split by type ("Top 10 Movies", "Top 10 TV Shows"). A row that mixes anime, series and films also needs the engine to merge three catalogues, and each has its own idea of "popular". One kind per row needs no new code in the engine, and it keeps each tab (Anime, Series, Films) full: the tab shows the rows of its own kind.

**Rejected.**

- *The Netflix growing tile* (the tile grows in place and plays a preview). It is a big change, it needs video in the tile, and our design plan says the app should not be a Netflix copy.
- *A "Coming soon" row.* The catalogues hide upcoming titles on purpose (`drop` rules in `sources.json`). A row for them needs a new sort, and a new sort value would make every old app refuse the document. It needs its own plan.
- *A "Because you watched" row.* It needs a similar-titles source we do not have for every kind.

**Trade-offs.**

- The numbers on the website and the desktop app share one width (80 px) so the row has no uneven steps, and "10" is drawn smaller than the TV's number so it fits. The TV gives "10" extra room, because its list does not need equal steps.
- Number sizes are fixed: they do not grow with a very large system font.
- "Top 10 films" and "Top 10 series" are "popular", not "today": Cinemeta has no daily chart. Only anime is "now", because AniList has a real trending sort. The names say so.
- The row names are data, so a name change is a publish and not a release.
- **Rollout order matters.** The server reads a new sources document without a deploy, but only a server that has this change cuts a ranked row to ten and sends `style`. So deploy the server first, and publish version 53 after. Publish first and the website shows "Top 10" over 24 plain tiles until the deploy ends.
- An old desktop app or TV app (before this change) shows a ranked row as a plain row of up to 24 titles, because it does not know `style`. The website is not affected: the server cuts the row.

## TV Settings has no scroll (2026-11-28)

Release 1.0.3 made the TV Settings page scroll, so that the update row could not fall off the bottom. It broke the remote: pressing Down from the top bar did nothing, so "Download and install" could not be reached. A scroll container takes the focus search for itself, and the search stops at the container instead of going to the buttons inside. Home, Browse and Search have no such container around their buttons, which is why they worked.

**Chosen.** The page does not scroll. The two notices stay at the top (right under the title), where they are always on the screen, and each takes room only while it shows. At 1920 by 1080 and 320 dpi (540 dp tall) the page fits with the update row and a saved key.

**Trade-off.** With both notices, a saved key and an error line all at once, the last line can touch the bottom edge. It is rare, and every button is still reachable. A page that must scroll later needs its own focus handling, and a test on a real remote.

**How it was checked.** On the TV emulator at the real TV's size: Down from the Settings tab lands on "Download and install", Down again on the key field, again on "Save and check", and Up goes back to the bar. The same steps on the 1.0.3 build stopped at the bar.

## The TV home hero says when a title comes (2026-11-28)

The title page of the TV already said "Coming 9 January 2027" in place of Play. The facts line of the home hero still showed the year, so the website, the desktop app and the title page said one thing and the home hero another. Now `facts` in `HomeScreen.kt` uses `Title.comingSoon` in place of the year, as `detailFacts` does.

**Why this changes little today.** The catalogues drop upcoming titles from their lists on purpose, so no home row holds one right now (I asked the local server for every row). The words show when a row does hold such a title, for example a "popular" row that gets one from AniList. A unit test (`LogicTest`) covers the three cases: a title that is out, one with a date, one with only "Coming soon".

## The Top 10 number is never cut off on the TV (2026-11-28)

On the TV, moving back to the first card of a Top 10 row scrolled the row until the poster was clear of the left edge, and the big number to its left went off the screen: only a sliver of the "1" showed. The cause: the scroll rule (`LeastToShow`) keeps the card that has the focus in view, and the number is not part of that card. The number is a separate text beside the poster.

**Chosen.** `RankedCard` tells the scroll rule that the poster belongs with its number (`withItsNumber` in `Components.kt`: the area the poster asks to show starts at the number's edge). It is the same idea as `roomForName`, which makes room for the name under a poster. **Rejected:** a larger margin for every row (it changes plain rows too), and a number drawn inside the poster (it would cover the picture).

**How it was found and checked.** The user saw it on the TV. On the emulator at the TV's size, the same keys (right four times, left four times) cut the "1" on the old build and show it in full on the fixed one. My first test after the Top 10 change missed it, because it went back only to card 5 and 6, never to card 1.

**Desktop: the number is as tall as the poster (2026-11-28).** The first desktop version drew the Top 10 number at the foot of the whole tile, so it sat beside the name under the poster, and the name touched it. The number box is now exactly as tall as the poster (`TILE_HEIGHT`), so the number sits level with the foot of the poster. The website does the same. Checked by running the desktop app and looking at the window: the first time I saw the desktop screens.

## New fonts: Allo for the interface, Katagami Sans for titles (2026-11-28)

The owner gave two font families to use everywhere: **Allo** first and **Katagami** second. All three apps (website, desktop, TV) now use them. They replace Hanken Grotesk and Shippori Mincho. The manga apps are a separate product and are not changed.

**The owner wants no serif font at all.** My first version used Katagami Serif for titles, because titles had been a serif. The owner said no: only sans-serif. So titles use **Katagami Sans**, and there is no serif face left in the apps (the fallbacks are sans-serif too: `system-ui, sans-serif` in the website's `tailwind.config.ts`). The design plan's old wish for "a display serif for titles" no longer holds.

**Chosen.** Allo is the interface face, the role Hanken Grotesk had. Katagami Sans is the title face, the role Shippori Mincho had. Katagami is a family (Sans, Serif, Text, Round, Mono). Sans is the one that fits "only sans-serif". Titles stand out from the interface by size and weight (600), not by a second kind of letter. If a different Katagami cut is wanted later, it is one file and one name in each app.

**Made small.** The source files are 350 KB (Allo) and 7 MB each (Katagami, because it carries Japanese). So each app keeps a subset: Latin letters, Latin-1, the handful of Latin Extended-A letters real titles use (the macrons of romaji like Tōkyō, œ, š, ž, ł), common punctuation and the score star. Kerning, ligatures and tabular numbers stay. Hinting, the contextual alternates meant for code-style text, and the combining-mark rules are dropped.

- **Website:** one variable woff2 for each, weights 400 to 600 only (the UI uses 400, 500 and 600, never bold or italic). Allo's optical size is fixed at 14. Together 52.5 KB, against 98 KB before (`allo-wght.woff2` 29.9 KB, `katagami-sans-wght.woff2` 22.6 KB). One title file replaces two, and the title font has a fallback sized to match, so a title does not jump when the font arrives.
- **Desktop and TV:** static files, Allo at 400, 500 and 600 and Katagami Sans at 400 and 600, 197 KB together against 313 KB before. Optical size is fixed at 14, so the three apps draw the same letters.

**A bug the new files fixed.** The old desktop files for Medium and SemiBold all carried the name "Hanken Grotesk Regular". The text system skips a font whose internal name it already has, so only the Regular file was ever used, and the weights the code asked for were not drawn. Each new static file has its own name (RIBBI naming: the family in name 16, the weight in 17, a unique PostScript name). On the desktop the weights now show: the active tab and the section titles are really semibold. The text looks a little bolder than before, because it is what the code always asked for.

**Rejected.**

- *Katagami Serif for titles.* The owner does not want a serif.
- *Katagami Text, Round or Mono for titles.* Text is close to Sans, Round is softer than the rest of the design, and Mono is for code.
- *One variable file in the desktop and TV apps.* Variable fonts need extra handling in the desktop text system and in Compose, and static files are smaller than the variable one for three weights.
- *Keeping all of Latin Extended-A.* It costs about 12 KB per file for letters almost no title uses. Other letters fall back to the system font, as they did before.
- *Keeping the 秋 mark in the title font.* The mark is only mentioned in the design plan, and no screen draws it.

**Trade-offs.**

- Allo's outlines have twice the points of Hanken's, so Allo is the heavier of the two (about 42 KB a weight against 31 KB).
- Characters outside the subset (Polish ą, Czech č, Turkish ş, Vietnamese, Japanese) fall back to the system font, as before. A fuller subset is one change to the build.
- With two sans faces the difference between a title and the text is smaller than with a serif. Size and weight carry it.
- On the TV every line sits about 12 px higher than before, because the new fonts have different line metrics. Layout is stable and nothing is cut off.
- The license (SIL OFL 1.1) texts are in `licenses/`, and `ATTRIBUTION.md` says how to make the subsets again.


## The TV player has the controls of the desktop and the website (2026-11-28)

The TV player had a thin line, a time and two buttons. The desktop and the website have a transport row, the time left, the buffered part, speed and an episode list. The owner said the TV player was bad next to them. Now the TV has the same set, built for a remote.

**What it has.** At the bottom: the time played, one timeline, and the time left (as `-12:34`). Under it, one row of buttons. At the left: Play or Pause, back 10 seconds, forward 10 seconds and Speed. At the right: Audio, subtitles and source, Episodes, and Next episode. At the top: the title, and under it the episode. The timeline shows what is loaded (soft), what is played (amber) and a round mark at the place.

**Seeking.** Left and Right still seek, but they now move a target, and the video jumps once, 0.6 seconds after the last press. The timeline and the time show the target at once, and the line grows while it moves. Presses that follow each other within 0.7 seconds go further each time: 10 seconds, then 30 after three, then a minute after eight. A two-hour film is crossable in a few seconds, and one press is still 10 seconds.

**Speed** cycles 0.75, 1, 1.25, 1.5 and 2 with one button. Its tip says the speed now. It is not saved: the next video starts at normal speed.

**Episodes** is a second panel at the right, the same look as Audio and subtitles. It lists the episodes that have aired, the one playing has the amber tick, and the remote starts on it. Picking one saves the place and plays that episode. It shows only for a title with more than one episode.

**Up next.** In the last 40 seconds of an episode that has a next one, a card says which episode comes and in how many seconds. The next episode already started by itself at the end; the card only says so.

**Rejected.**

- *A focusable timeline.* A remote needs one more key press to reach it, and Left and Right already seek from anywhere. The bar is a display, not a control.
- *Picture previews on the timeline* (Netflix has them). We have no preview images for a stream.
- *Volume.* The TV and its remote own the volume. A second one in the app would only fight them.
- *Subtitle timing.* The desktop and website can move subtitles in steps. ExoPlayer cannot move a loaded track, and a cue-shifting layer is a lot of code for a rare need.
- *Skip intro.* We still have no intro times from any source.
- *A button on the Up next card.* Focus would leave the screen for a card that goes away by itself, and Left and Right would stop seeking.

**Trade-offs.**

- The bar shows with the first Down press and focus moves to the buttons with the second. This is as before.
- While a seek is waiting, the picture does not move yet. The 0.6 seconds is the price of one jump instead of many.
- The three new icons (back 10, forward 10, speed) are from the same Solar set. They are added to `content/manga/fetch-icons.py`, which wrote them.

## Faster and smaller: what was measured, what was changed (2026-11-28)

The owner asked for faster start, faster screens, faster content and smoother scrolling, and the smallest builds, in the website, the desktop app and the TV app, with no change to the look or to what the apps do. Each change was measured before and after. Only changes that moved a number were kept.

**How it was measured.** Website: a local production build (`next build`, `node server.js`) loaded in a new Chrome window each time, with the CPU 4 times slower and the network at 9 Mbps and 40 ms, 14 runs, the median. The pictures and data come from the real API in both cases. Desktop: the same source built twice, with and without the new settings, the size of the file, and the time from launch until the window is on screen (read from the window list), and the memory 6 seconds later. TV: `apps/tv-android/scripts/bench.sh` on the real TV (3 weak cores), and a system trace (Perfetto) of 24 key presses along a row.

| What | Before | After |
|---|---|---|
| Website: script shared by every page (first load) | 207 kB | 104 kB |
| Website: home page script, first load | 243 kB | 140 kB |
| Website: watch page script, first load | 267 kB | 164 kB |
| Website: script downloaded before the page finishes loading (home) | 271 kB | 169 kB |
| Website: time the main thread is blocked while loading (home) | 67 ms | 27 ms |
| Website: page finished loading (home, 4 times slower CPU) | 650 to 740 ms | 560 ms |
| Desktop: program file on macOS | 63.1 MB | 37.7 MB |
| Desktop: macOS download (disk image) | 50.3 MB | 36.3 MB |
| Desktop: window on screen after launch | 270 to 300 ms | 270 to 290 ms (the same) |
| TV: download (APK) | 12.3 MB | 7.2 MB |
| TV: first frame after launch | 490 ms | 490 ms (the same) |

**Website: PostHog is loaded after the page.** The analytics script was in the first bundle of every page, 103 kB that nothing on the screen needs. `instrumentation-client.ts` now loads it when the page has finished loading and the browser is idle (or after 4 seconds at most). `lib/analytics.ts` keeps calls made before it arrives (up to 30) and runs them in order when it is ready. Nothing is lost except an error thrown in the first second, before the error handler exists. The first page view is counted when PostHog starts, as before.

**Desktop: a `dist` profile.** The program was built with the plain release settings, so it carried its symbol tables (the names that only a debugger reads), and every crate was built as a separate unit. `[profile.dist]` in `Cargo.toml` links it as one unit (`lto = "fat"`, one code unit) and removes the symbols. The code did not get smaller (27.5 MB of machine code against 30.6 MB), the symbols were the 25 MB that went. The two bundle scripts build with this profile. It is a new profile and `release` is unchanged, because the server's CI build uses `release` on a small machine, and fat linking needs much more memory and time. The disk image is now LZMA (`ULMO`) instead of zlib (`UDZO`): 28 % smaller for this app, and macOS 12, the app's minimum, reads it. The Windows installer was already LZMA.

**TV: the engine's libraries are compressed in the APK.** Android's default stores them as they are, so they can be mapped from the APK. That costs 5 MB of download for libraries that compress to 40 %. `useLegacyPackaging = true` stores them compressed and unpacks them at install. Installed size is the same as before. Start was measured on the real TV: the same.

**What the TV trace showed (not a code change).** A TV that installs the app with `adb install` or the in-app update has the app in the state `verify`: the system has not compiled it ahead of time, even though the app carries a baseline profile and the system's setting for installs is `speed-profile`. The app then runs through the interpreter and the JIT compiler (691 ms of JIT time in 9 seconds of scrolling). After `adb shell cmd package compile -m speed-profile -f live.akidev.tv`, measured on the real TV: first frame 490 to 360 ms, home rows on screen 890 to 490 ms, first poster 900 to 655 ms, main thread CPU while scrolling 2166 to 797 ms. The system does this by itself, but only in its idle maintenance, so the first day after an update is slower. I tried to bring the profile with the install as a dex metadata file (`base.dm` in the install session): the system took it (`install-dm`) but still did not compile, so the idea was dropped. The scroll itself stays at a median of 34 ms a frame after compiling, and the trace shows the app waiting for a free buffer for 12 ms of each frame: the TV's graphics and display path is the limit, not our code.

**Rejected.**

- *`panic = "abort"`.* It would save about 3 MB on the desktop, but a panic in any task would close the app (today only that task ends).
- *Smaller backdrop pictures on the TV.* Decoding a 1280 by 720 picture takes 50 to 130 ms on a background core, but a smaller one would look soft behind the hero.
- *Removing license files from the TV APK.* 20 kB, and the license text of JNA must be shipped.
- *Removing the encoder libraries from the macOS app.* They are 15 MB, but the video library is linked against them and will not load without them. A slimmer video library build is the next real step for the desktop download.
- *`opt-level = "s"` for the desktop.* It would make the program smaller and the drawing code slower, and scrolling is what the owner wants better.

**Left as it was.** The website's pictures, fonts and edge rules (done on 2026-10 and earlier), the TV's rows and caches, and the server.

## TV player: separate Subtitles and Source buttons, a wider time, Back closes a panel at once (2026-11-28)

The owner saw three things on the TV. The time left (`-2:22:47`) wrapped onto a second line. There was one button for audio, subtitles and source, while the desktop player has one for subtitles and one for source. And, found while checking this on the TV: the first Back press did not close a panel.

**Chosen.** The two time labels have a fixed width of 112 dp, do not wrap, and the right one is aligned to the end; a film of 10 hours still fits. The bar has two buttons at the right: Subtitles (the audio tracks and the subtitles, as before) and Source (the copies of the film, the remote starts on the one playing). Episodes and Next stay beside them for a series. The panels have one shared frame (`SidePanel` in `TracksPanel.kt`).

**Back.** On the TV the first Back press only cleared the remote's focus (the amber ring went and the panel stayed), and the second closed the panel. The player now closes the panel on the first Back press, in its own key handler, and keeps `BackHandler` as a second way.

**Left as it was.** Two copies of the same release show as two lines with a tick each, because both have the same hash. That comes from the list of copies and was not changed.


## Links that open the app, and repositories at any address (2026-11-29)

Plan and research: `docs/plans/DEEP_LINK_PLAN.md`.

**One public link.** `https://app.akidev.live/add?url=<address>` adds a repository. Add `&source=<id>` and the sheet says "Add and install <name>". `https://app.akidev.live/add-source?url=<address>` adds one source from its file. A site owner needs no account and no help from us: they put the link on their page. Why https and not only `akimanga://`: a custom link does nothing when the app is missing, and Discord, Reddit and GitHub pages do not make it clickable. The `akimanga://add-repo` and `akimanga://add-source` links stay, with the same query, because the web page uses them for its "Open in Akidev" button. Alternative rejected: a separate link host for each repository owner. Universal Links and App Links only work for hosts we control.

**The link never adds anything.** It only opens the same sheet a pasted address opens, with the name, the host, signed or not, and the source list. The person taps Add. The web page does not read the address either. It checks that it is `https` with no login, and hands it to the app.

**One place reads the links.** `crates/manga/src/link.rs` (`read_link`, exported to both apps as `readLink`). Before, each app had its own copy of this code. A text that is not one of our links is a repository address, as before. A link of another host is not ours: `https://evil.test/add?url=…` is read as a plain address, not as a command.

**A repository can be at any address.** Before, every address was made into a folder and `index.json` was added. Now `repo::bases_of` gives the places to try, and `repo::open` returns the first that holds an index:

- GitHub links become raw folders, as before.
- A link with a query, or ending in a `.json` name that is not `index.json`, is the index itself.
- A link ending in `index.json` is its folder (this keeps the identity of repositories added before).
- A link with a slash at the end is a folder.
- Any other link may be either, so the link itself is tried first and then the folder.

What is kept for a repository is that address. A folder ends with `/` and is read as `<folder>index.json`. Anything else is read as it is. So the database needed no change and old repositories work. A body that is not an index (a web page, say) is "nothing here", and the next place is tried. A signature or hash problem is never skipped over.

**Files and signatures.** A file in the index is a path next to the index, or a full `https` address. Both are safe because every file is checked against its `sha256`. A signature is `index.json.sig` next to a folder, `<address>.sig` for a `.json` address, or the new `sig_url` field in the index. An address with a query needs `sig_url` when it names a key. The key is still the one the first index named.

**Adult sources on iPhone.** The iPhone app does not list adult sources, so "Add and install" on iPhone skips a named source that is adult. Android installs it.

**Alternatives rejected.** A hosted page that reads the repository (it would need a server and see the address). Probing the address with several requests for a guess about the format (the list above needs at most two).

**Words people see (2026-11-29).** The sheets and screens no longer say "repository", "signed", "address" or "OPDS feed". A repository is a "source list". "Signed" is "Protected" (Akidev warns you if someone else takes the list over), and "Not protected" says who can change it. An address is a "link". The code, the keys in `content/manga/copy/` and the `akimanga://add-repo` link keep the old names, because people never see them. The sheet also shows "From <host>", so a friendly list name cannot hide a strange site. Alternative rejected: renaming the code too (large change, no benefit for the reader). "Protected" is the honest short word for a signature: it proves the list has the same owner as before, not who that owner is, so the long text says exactly that.

**Akidev's own signed source list (2026-11-29).** The "Add Akidev sources" button and its link add `https://sources.akidev.live/read/v1/index.json`, not the GitHub repository. Why: the raw GitHub list is not signed, so the app said "Not protected". The `manga-sources` repo now has a CI step (in `.github/workflows/check.yml`) that, after the fixture checks pass on `main`, builds a signed copy of the list with `akidev-manga-cli index --key` and uploads it to the R2 bucket `akidev-sources` under `read/v1/` (the bucket `sources.akidev.live` shows). The list in git stays unsigned, so the check "the committed index is what the CLI writes" keeps working. `v1` is the format of the list: a change older apps cannot read would go to `read/v2/`, and v1 would stay for them. Keys: a new key just for manga lists (not the key of the sources document), kept in the `MANGA_SIGNING_KEY` secret of `manga-sources` and in `.secrets/manga-sources.key` here (ignored by git). The app pins the key the first time, so this key must never change. The upload token is a Cloudflare token that can only write that one bucket. Alternative rejected: a Cloudflare Worker that signs on request (the secret key would live on the server, and a list that changes rarely does not need it).

**The add page is the app (2026-11-29).** `app.akidev.live/add` and `/add-source` show one thing: an iPhone with the app's Discover screen (made-up art) and the add sheet rising over it, drawn with the app's own sizes (points scaled with container units) and the sheet's soft curve. Nothing else is on the page. Everything a visitor can do is in the sheet: "Add source list" (this is the real link that opens the installed app), Cancel, App Store, Google Play and Copy link. Cancel puts the sheet away; tapping the screen brings it back. The sheet can be dragged: it follows the finger, pulling up is resisted, and a flick is carried on with Apple's momentum formula to decide if it leaves. The page shows real data only for Akidev's own list (it reads that one fixed address on the server, cached five minutes). For any other link it shows the host and no list, because a page that fetches whatever a link names would be a way to make our server call any address. The phone is not hidden from screen readers here (`Phone` has `decorative={false}`), because it is the whole interface. Code: `components/add-phone.tsx`, `add-link.tsx`, `lib/add-link.ts`. Not done: handing the finger's speed to the animation (CSS transitions cannot take it), so a flick decides, but the settle always uses the same curve.

**The real iPhone frame, and "Open in Akidev" (2026-11-29).** The add page now draws the phone with the iPhone 17 frame picture the launch film used (`apps/web/public/phone/iphone17-frame.webp`, 1311 x 2708, copied from `design/ad/launch-video/video/assets/frame/`; it has a transparent screen opening of 1204 x 2620 at (54, 44)). The page's screen sits in that opening and the frame is drawn over it, so the island and the rounded edge are the real ones. The picture is used as it is, with no shadow or glow added: Apple's marketing guidelines ask for its product bezels to be used unmodified. I could not find where the file came from. If it did not come from Apple's Design Resources, replace it with the bezel from there (the screen numbers in `add-phone.tsx`, `FRAME`, are the only thing that changes). The sheet's yellow button now says "Open in Akidev", because that is what it does: it opens the installed app, which asks the real "Add" question.

**A wall of covers behind the add page (2026-11-29).** The page behind the phone is a field of the 43 covers the launch film used, in 18 columns that start at different heights, under a 45% dark layer (`CoverWall` in `components/add-phone.tsx`, list in `lib/covers.ts`). They are WebP, 168 px wide, about 8 KB each (452 KB all), made from `design/ad/launch-video/assets/covers` with `magick -strip -resize 168x -quality 48 -define webp:method=6`, and load lazily. The page is exactly one screen high, so it never scrolls, and the sheet does not drag any more (Cancel closes it; tapping the screen brings it back). These are real series covers: the landing page says its screens are made-up art, so if that matters, swap the pictures in `public/phone/covers` (the list is `COVERS`).

**The landing page's flat phone no longer slides down on load (2026-11-29).** Before the 3D phone is ready, the page shows a flat phone placeholder under the opening words. Its first position was a guess (`35svh`); the real place is measured after the page starts, so the phone was drawn at the guess, on top of the caption, and then slid down over 0.8 s. The guess stopped being right when the "Add Akidev sources" row made the opening taller. Now the phone is hidden until it has been measured, is put in place with no animation, and then fades in (`data-placed` in `feature-story.tsx`). Later moves (resize, scrolling through the story) still glide as before.

**Speed pass on the phone apps: measured, nothing changed (2026-12-04).** Goal was faster start, faster screens, faster content and smoother scrolling on iOS and Android. Rule I set: measure first, change one thing at a time, and undo any change that does not move its number. Result: no code change passed that bar, so none was kept. The numbers are in the list below. They come from the Android emulator and the iPhone 17 simulator, so they only compare one build with another. There is no real Android phone on this Mac and the physical iPhones were offline.

- **The engine is not the problem.** `crates/manga-ffi/tests/perf_bench.rs` shows every read under 0.1 ms (7 ms for the library right after a write). On iOS, reading the kept Home listing takes about 1 ms. The earlier pass already fixed this.
- **iOS start.** Time from process start to `AppModel.init` is about 650 ms. In the simulator most of it is dyld telling the debugger about each library, so it is a simulator cost. `AppModel.init` takes 14 ms. After it, `HomeView` starts its task about 280 ms later, and the kept listing lands about 90 ms after that. That 90 ms is not the engine: the main thread is busy with the first layout. A time profile shows about a quarter of the first render is the Swift runtime working out generic types for SwiftUI's views (`swift_getTypeByMangledName`, `swift_conformsToProtocol`). Only fewer or shallower generic views would cut it, and that is a big redesign for an unproven gain.
- **Android start.** First draw at about 240 ms, Home items at about 535 ms, first cover at about 660 to 750 ms. The wait between first draw and Home is the main thread waiting for the RenderThread's first frame (about 350 ms on the emulator's software GPU, mostly glass blur layers).
- **Android scroll.** 58 to 62 percent of frames are slow on the emulator. But in the slow frames the main thread spends almost all its time (4.5 s of 4.56 s) in `postAndWait`, waiting for the RenderThread. Compose work (recompose plus draw recording) is about 28 ms each across 100 frames. So scroll is GPU bound here, and an emulator cannot show whether it is slow on a real phone. The glass blur layers (`flush layers`, about 12 ms per frame) are the likely cost on a weak phone. They are the look of the app, so I did not touch them.
- **Test of my own change.** The new `akiZoomSource()` modifier (shared-element zoom) was removed in a test build: 61.8 and 62.0 percent slow frames without it, 58.9 and 58.0 with it. That is noise, so it stays.
- **Idle.** Home draws 0 frames when nothing moves (no hidden animation).
- **Not done because no number showed a gain:** the disk-cache `trim()` that lists all files after each download (Android), WorkManager's start (16 ms), reading the certificate files once (Android), and showing disk-cached covers in the very first frame. Each is a guess until a real phone shows it matters.

**Next step if this still feels slow on a phone:** record a Perfetto trace on the real Android phone (or a Time Profiler run on a real iPhone) of one cold start and one Home scroll. The scripts that did this are in the session scratchpad (`cold.sh`, `scroll.sh`, `q5.py`).

## Agent text was cut, and the design rules became a test (2026-12-04)

Basically, the root `CLAUDE.md` used to tell agents how the design should look. Now `apps/web/test/design-rules.test.ts` fails on a hex colour, a Tailwind palette colour, an arbitrary corner radius or an `ink/[0.xx]` fill. `apps/desktop/src/design/mod.rs` has a matching test with a cap of 25 colour literals that can only go down. Both run in CI.

We checked what the text was worth. Three fresh runs each, with all text, with only the design docs, and with a 3-line root file, on one task (a "Watch later" button). Every run passed the checks. The blind scores were median 92, 89 and 90 out of 100. No run opened `docs/`, `design/` or any README. Only one run read `CLAUDE.md`.

So `CLAUDE.md` is now 3 lines and `AGENTS.md` points to it. The vendored `vendor/librqbit/webui/CLAUDE.md` is gone. `design/DESIGN_PLAN.md` stays as a document for people, because other docs link to it. One task and three runs is a weak test. A 3-point gap (A over B) is inside the spread, and no document in that gap was opened.

## Bots, the ad page and the cache, after looking at the numbers (2026-12-04)

Basically, we read PostHog, Cloudflare and both store consoles and fixed what the numbers pointed at.

- **One crawler made the bounce rate look bad.** About 20,000 of 24,000 pageviews in November were one headless browser opening `/watch` pages once each. The site now challenges a `/watch` visit with no referrer and command-line scraping tools, and blocks four crawlers (meta-externalagent, SemrushBot, Reflectionbot, ElevenlabsCrawler) that made about half of the zone's requests in a day. `facebookexternalhit` stays allowed, because it makes the link preview for the ad's page. The rules are in `scripts/cloudflare-bots.sh`. Rejected: Bot Fight Mode, because on the free plan it cannot skip the API, and the apps call the API with their own user agent.
- **A phone is shown only its own store button.** Android sees Google Play, an iPhone sees the App Store, and a computer sees both. The ad page's job is one step. The server draws both buttons and the browser hides the wrong one after load, so the first paint never differs between server and browser.
- **The first screen is one line.** Taps came within about 20 seconds and most visitors never scrolled, so the "tap Add Akidev sources" sentence moved to the app's own first screen.
- **Pages stay in the edge cache for two minutes, not 30 seconds.** Crawlers are blocked now, so most of the saving comes from them. We kept it short because a deploy changes the script names a page lists.
- **`playback_failed` now carries `media_error`**, the browser's own error code, so a failure can be read later.

Not done: Meta changes (no access), the Play "trader status" declaration (it is the owner's legal declaration), and the iOS 26 floor (the owner's choice).

## The add link tries the app, then the store (2026-12-04)

Basically, a web page cannot ask a phone "is this app installed?". So the add link tries to open the app and falls back to the store when that fails.

- **Android Chrome:** the "Open in Akidev" button uses an `intent://` link with `S.browser_fallback_url`. Chrome opens the app if it is there, and goes to Google Play if not. No timer. The Play link carries `referrer=utm_source=akidev_web&utm_medium=add_link`, so Play Console counts those installs.
- **iPhone Safari:** the `/add` and `/add-source` pages set Apple's own banner (`apple-itunes-app`) with `app-argument` set to the page's link. "Open" lands on the add sheet, and "Get" goes to the store. Rejected: reading the clipboard after install, because iOS shows a paste prompt that looks hostile.
- **Instagram, Facebook and iPhone Safari buttons:** the page opens `akimanga://`, then waits two seconds. If the page was never hidden, the app did not open, so it goes to the store of this phone (`add_app_missing` is tracked). On an iPhone with no app, Safari may flash its own error first.
- **A computer** keeps the old behaviour: it has no app to open.

Not done: a deferred deep link after install. Android could read the Play install referrer on first launch and open the add sheet by itself, but it needs the `installreferrer` library and an app release. iPhone has no clean way.

## Android remembers the add link through the install (2026-12-04)

Basically, when Chrome sends a phone without the app to Google Play, the Play link now carries the add link inside its install tag (`add=`). On the first start, the app reads that tag with Google's Install Referrer library (`apps/manga-android/.../InstallLink.kt`) and opens the same add sheet. This is the Android half of a "deferred deep link".

- The app accepts only `https://app.akidev.live/add?...` and `/add-source?...`. Anyone can write an install tag, so any other address is ignored.
- It reads the tag once per install (`installReferrerRead` in the `aki` preferences). If Play does not answer, it tries again at the next start. A link that opened the app itself wins over the tag.
- iPhone still has no equivalent. Rejected: clipboard, because of the paste prompt.
- Needs a new app release (version 1.9). Until then, the tag is written but nothing reads it. Not tested through the real Play Store, because the install referrer only exists for installs from Play.

## One tap adds the list and every source (2026-12-04)

Basically, the "Add a source list" sheet in both apps now has one yellow button at the top, "Add all sources". It adds the list and installs every source in it, so a new user taps once and can read. Before, the button was under the list and only added the list, and the user had to install sources one by one in Settings.

- Adult (18+) sources are not installed by this button. They stay off until the person turns them on, as with "Add Akidev sources" on the first screen.
- A link that names one source (`source=`) still installs it. On Android that holds even for an 18+ source. On iPhone the app never lists 18+ sources.
- The button sits above the list and the disclaimer so it is on screen without scrolling.
- The old text "Add and install {name}" is no longer used. Files: `RepoAddSheet.swift`, `RepoAddSheet.kt`, `content/manga/copy/sources.json`.
- Trade-off: if one source fails to install, the loop stops and the sheet shows an error. The list itself is already added then.

## The iPhone strip returns to the place you left (2026-12-05)

Basically, after a full quit, "Continue" put the long strip about a quarter of a screen above where you stopped (244 points on an iPhone 17). The page and chapter were right. Only the spot inside the page was wrong. The fix is in `StripReader.restore()` and `StripRows` in `ReaderView.swift`.

- Cause 1: `.scrollPosition($position)` had no anchor, so `scrollTo(id:, anchor: .top)` only brought the page into view and left it at the bottom of the screen. The miss was the screen height minus the page height (about 222 points for a 556 point page). It is now `.scrollPosition($position, anchor: .top)`.
- Cause 2: the restore added the offset to `scroll.y`, but pages above the target were still using a placeholder height and grew when their pictures came in. The strip corrects for that and ends up 62 points (the top safe area) off. Now each row reports where its top is, and the restore adds the offset to where the target page's top really is (`scroll.watchedTop`), not to the old `scroll.y`.
- Cause 3: the saved offset is rounded down to 40 point steps (`RowSpan.step`). A strip put back at a step comes to rest a fraction of a point short, which rounded down to the step before, so each reopening moved the place up by 40 points. `RowSpan.init(frame:)` now allows 1 point of slack.
- Result on the simulator (a tall chapter, a real swipe, quit, Continue, twice): the screen came back at the saved place, 27 points above where reading stopped. That is inside the 40 point step. The second reopening did not move it.
- Not solved: in one test case (the last page, 100 points down) the strip still stopped 62 points short. Scrolling in SwiftUI lands exact, then falls back by the safe area, and sometimes comes back when the strip is shown, sometimes not. I did not find why, so I did not add more code to chase it. The 40 point step stays as it is.
- Rejected: moving the strip again until it is within a point of the saved place. It overshot by hundreds of points in some cases, because the bounce is not always the same.

## Growth pass: user agent, ad page speed, store text (2026-12-07)

Basically, three small steps from the growth plan. None adds tracking to the apps.

- User agent: the shared Rust client (`crates/manga/src/http.rs`, `user_agent()`) now sends `AkiManga/<engine version> (ios|android|desktop)` instead of `AkiManga/1.0`. The point: the owner's Cloudflare count of `/read/v1/index.json` can then be split by platform and version with no ID of the user. Trade-off: the number is the engine version from `Cargo.toml` (0.1.41), not the store version (1.10). It changes only when someone bumps the workspace version. Rejected: passing the store version from Swift and Kotlin through the FFI. It is more code in three places for one label.
- Launch count: the count that matters is the `/read/v1/index.json` requests from real visitors (`requestSource: eyeball`). On 5 Dec that was 246 in Cloudflare against 253 in PostHog, so the two agree. The raw Cloudflare total (1,395) also counts the `.sig` file and each source file, so do not use it.
- Ad page: the heading no longer fades in. It is the largest item on the first screen, so a 0.35 second fade delayed it. The iOS 26 note under the buttons is darker and bigger. PostHog on the web drops the "Java object is gone" error that the Instagram and Facebook browser throws by itself (`instrumentation-client.ts`).
- Store text: a draft only, in `docs/plans/STORE_TEXT.md`. Not in the consoles.

## Loading states and layout shift in the apps (2026-12-12)

Basically, I looked at every loading state in the iPhone and Android apps to see what jumps when the real thing arrives. Only one place did: the pages of the long strip.

- What is not a problem. Covers, the billboard and the paged reader all keep one shape before and after the picture (`fill` or `free` in `AkiImage`). Nothing moves there. The spinners (home feed, chapter list, book catalogues) are not skeletons. They show no row shape, so there is nothing to match. I did not replace them with skeletons: that would change how the app looks.
- What jumped. A strip page holds a guessed height until its picture arrives: the shape of the page if known, else the average of pages seen, else 1.4 times the width. Pages in one chapter have different shapes, so the guess was often wrong. In a test chapter with mixed page heights, 4 of the first 7 pages were wrong on Android (off by 1.6, 0.1, 1.75 and 0.83 page widths) and the same pages were wrong on iPhone.
- Chosen. Read the shape of the pages around the reader before their pictures come. `AkiImageLoader.shape` (Android) and `ImageLoader.shape` (iPhone) ask for the first 32 KB of a picture and read its width and height from the head (`BitmapFactory` bounds, ImageIO). `ReaderModel.peekShapes` does this for 18 pages around the reader and 15 pages of the next chapter, once per page, and the result goes to `noteAspect` like before. Nothing is kept.
- iPhone also needed `aspects` in `ReaderModel` to be watched (it was `@ObservationIgnored`). A row that was drawn with a guess now takes the real height as soon as the shape is read. Android already did this, because it is a state map.
- Rejected: a skeleton with fixed page heights (still a guess). Reading the whole picture early (that is what the warm-up already does for 3 pages, and it costs real data). Asking the engine for sizes (sources do not give them).
- Trade-off: one more small request per page, about 32 KB. A source that ignores the range sends its whole body, and the app stops reading after 32 KB. A picture whose size is not in its first 32 KB keeps the old guess.
- Measured with a local test source (`Madara`-shaped, mixed page heights, 300 ms delay, 600 KB/s) on the Android emulator and the iPhone 17 simulator. Android: pages 1 to 6 were exact after the change, where pages 0 to 3 had been off before. Page 0 is read before the strip is shown, so it is not seen. iPhone: before, a page across the top of the screen grew from 1045 to 1608 points when its picture came. After, every row height change happened in the first half second after opening, and none while scrolling. That is one run each, on different chapters.

## Skeletons for the lists that used a spinner (2026-12-12)

Basically, four loading spots showed a spinner and then jumped when the real rows came: the home feed (all sources, and one source), the chapter list on a series, a book catalogue (first load and "Show more"), and each catalogue's answer in book search. They now show a skeleton: a grey shape for each thing that will come.

- Chosen: draw the real component with made-up words and no picture. On iPhone that is `.redacted(reason: .placeholder)` on the real `AkiListCard`, `AkiShelf` and `AkiPoster` (`UI/AkiSkeleton.swift`). On Android a flag (`LocalSkeleton`) makes `AkiText` draw a grey bar the size of its words and no words (`AkiSkeleton.kt`). The real component sets every size, so the skeleton cannot drift from it.
- The leading picture is one plain block. It has no real component to reuse, because the real one carries glass badges. So its height is one shared number, `AkiBillboard.height` (iPhone) and `AkiBillboardHeight` (Android), used by both the picture and the block.
- Shape: the feed shows the leading block and two shelves, four posters each. The first shelf of a single source is the Top 10, with its numerals, so it is drawn narrower (116) like the real one. Lists show 2 to 5 cards, as many as fit about one screen.
- Motion: a slow fade between full and half strength. Still when Reduce Motion is on. No sweeping light, because the reader's page placeholder already has one and a list of cards is not a picture.
- Not chosen: a skeleton for the other spinners (a small button, the voice download, sharing). Those wait on one action, not on a page, so a ring is the right shape.
- Rejected: fixed-size grey boxes written by hand for each screen. They need a second place to change whenever a row changes.
- Measured with the local test source and a 12 to 15 second delay on pages. Feed: the loaded "Top 10" heading and subtitle sat at the same position as the skeleton bars on both apps (Android 1802 to 1863 and 1868 to 1915 px). Chapters: the loaded label and title bars matched the skeleton on Android (1427 and 1490 px), and card height and spacing matched on iPhone (about 300 px with a 337 px step).
- Not opened: the catalogue and book search screens. They use the same `AkiListCard`, so the same sizes apply, but I did not see them on a screen.

## The presenter ad, first cut (2026-12-12)

Basically, this is a 34 second, 9:16 ad for the manga app. A made person talks to the camera about pop-ups on manga sites, and then the real app shows the fix. It lives in `design/ad/ugc/` and it is a first cut for the owner to judge.

- Chosen: a made presenter, not a filmed one. The owner picked this. The picture, the voice and the two face clips come from ElevenLabs (flow "Akidev presenter ad"). The face is on screen for about 9 seconds in two clips. The other 25 seconds are the app, so only two face clips cost money.
- The presenter says "you", never "I". A made person cannot say "I use this app" as a true statement, and ad rules for made people (FTC, ASCI) say so. Each face clip also carries a small "AI presenter" line. The AI label of TikTok and Instagram must be turned on at upload.
- Chosen: a real recording of the real app, not drawn screens. The owner asked for it. It was recorded on a clean iPhone 17 simulator named "Akidev Ad", after "Add Akidev sources". This means real covers and real pages are in the ad. That is a new choice: the store screenshots use made-up art. An ad review can still object to real covers, so the made-up art in `design/store-screenshots/` stays the fallback.
- The source name is never shown. Discover and Settings are not in the ad. The series page shows a source chip, and `cut.sh` blurs it.
- The problem scene is made up: a browser called `manga-site.example`, grey panels, four pop-ups marked "AD". No real site and no real ad brand.
- Every claim is in `docs/plans/STORE_TEXT.md` or is true of the reader: no ads in the reader, it keeps your place, chapters download, no account, no tracking.
- Cut: "It even reads your books aloud". The simulator had no book and no voice installed, so there was nothing true to show. Without that line the film is 34 seconds, not 36.
- Cut: an airplane mode shot. The simulator has none, and a faked one is a lie. The download shot shows the long press, "Download", and the "Downloaded" mark.
- A simulator recording shows no finger. So a yellow ring marks each tap. One ring (the second reader tap) sits 144 px above the real touch point, because the words covered it.
- The voice lines over the app play 7% faster. The two face lines play at their own speed, so the mouth still matches.
- Words stay inside x 110 to 830 and y 290 to 1245 on the 1080 by 1920 frame. That is the part TikTok, Reels and Shorts leave free. HyperFrames `check` reports no layout error.
- Rejected: one long face clip for the whole ad (about four times the cost, and less app). The ready-made "UGC" apps in ElevenLabs (they want a product photo, and this product is a phone app). Music in the first cut (there is no file for it yet, only small sounds on the pop-ups).
- Trade-off: the face clips are draft quality (the "turbo" avatar model). The owner decides on the face and the voice first. Then a better model can make the two clips again.
- Not verified: I cannot hear sound. I picked voice takes by length and clean pauses. The owner must listen, most of all to how "Akidev" is said.

## The presenter ad, second cut: real phone, real browser (2026-12-12)

The owner saw the first cut and said the parts made in code looked made in code. The face clips were fine to leave. So everything drawn by hand in `design/ad/ugc/video/index.html` was thrown away and done again. The file is `out/akidev-ugc-v2.mp4`.

- Chosen: the pop-up scene is now a real recording of the simulator's own Safari. Basically, a browser drawn in HTML can never look like Safari, so the real one is used. A small made-up manga site lives in `design/ad/ugc/site/`. Each tap on it opens a new tab with an ad page, like the real sites do. The tab view at the end shows Safari's own "20 Tabs" label. Nothing in that scene is drawn by the film.
- The made-up site copies the look of real ones. I looked at pictures of real manga sites and their pop-ups first: a dark header with "Chapter 80/214", an "Attention, install the VPN app" sheet over a fake video bar, a "press Allow to prove you are not a robot" page, a "Congratulations" gift page, an "update your browser" page, a "your file is ready" page. No real site name and no real ad brand is on it.
- Left out on purpose: the "confirm you are over 18" page, the "your phone has 3 viruses" page and gambling ads. They are the most common ones on real sites, but they are the ones an ad review refuses first.
- The address bar shows `mangaroom.localhost`. `cut.sh` blurs that text in each page clip. People who post screen recordings blur site names too, so it reads as normal.
- Chosen: every recording sits in the real iPhone 17 frame (`design/ad/launch-video/video/assets/frame/iphone17-flat.png`, the same one the website uses). The screen box uses the same numbers as `design/store-screenshots/shot.html`: left 3.95%, top 1.6%, width 92.2%, height 96.8%. The recording already shows the Dynamic Island, and it lines up with the one in the frame.
- Chosen: the words, chips and the last scene use the look of the store pictures, not a new one. Katagami Sans for big words, Allo for small text, the one yellow, soft yellow balls and a white ring behind, white chips with a yellow check. The point is that the ad and the store page now look like one product.
- Words: black text on a white box, one yellow box behind the word that matters. Before, it was white capital letters on a black pill, which is the default look of every generated ad.
- The three claims are now three check chips under the tilted app icon, one on each spoken beat. Before, they were three black full-screen cards. The last card is "Tired of pop-ups?", the icon, "Akidev" and the two store buttons. The line "No account. No ads. No tracking." is gone from it, because the chips said it two seconds earlier.
- A tap is a soft grey dot, like the touch dot of a screen recording. Before, it was a thick yellow ring with a black edge.
- The phone moves up two times (tab view, Continue button). The thing to see is at the foot of the screen there, and the apps cover that part of the picture.
- The old way plays on a dark stage and the app plays on the yellow one. That is the only "before and after" signal, and it needs no words.
- Rejected: a second Dynamic Island or a status bar drawn by the film (the recording has both). A swipe mark for opening the tab view (I do not know which gesture the recording used, so no mark is shown). New fonts from the web (the two brand fonts are already in the repo).
- Still open for the owner: the pages on the made-up site are the panel pictures from `design/ad/launch-video/`, and they look like real series pages. That is the same rights question as the real covers in the app shots. The ad pages also have button shapes ("ALLOW", "CLAIM NOW"), and Meta has a rule about fake buttons in ads.
- Checked: `hyperframes check` gives 0 errors, with layout, motion, contrast, craft and sound all ok. One warning is left: the box of the "You tap the page" words is reported at the right edge for TikTok, and the words themselves are inside. I looked at stills of every scene and at a frame sheet of the final file. The address text cannot be read at full size.
- Not verified: sound (I cannot hear it), and the film on a real phone inside TikTok or Instagram.

## The presenter ad, third cut: light music (2026-12-12)

The owner said the film felt bland with only a voice, and asked for light music made with ElevenLabs. The file is `design/ad/ugc/out/akidev-ugc-v3.mp4`. The picture is the same as the second cut.

- Chosen: one made track, `design/ad/ugc/eleven/music.mp3`, 34 seconds, no singing. It was asked for in three parts: a thin, curious start, then a happy groove, then an ending on one clear chord. So the track ends with the film and needs no cut.
- What came back, as the waveform shows it (I did not hear it): long soft sounds from the start, and short hits like light drums only from 22 seconds. I asked for the drums at 11 seconds, where the presenter says "Okay. Stop." The model did not follow that time. I kept the track as it is, because a splice made without hearing it is a bigger risk than a late drum.
- Level: the music sits about 11 dB under the voice (music near -28 LUFS, voice at -17). Basically, it must be heard on a phone speaker but never fight a word. It is one fixed level. A level that ducks on each word pumps, and that sounds cheap.
- A limiter at the end of the mix stops the voice plus the music from clipping. The whole film still measures -17.1 LUFS, with a peak of -1.2 dBFS.
- Rejected: a stock track from the web (a download and a licence to check). A second take to fix the drum time (it costs credits again, and the owner has not heard the first one).
- Not verified: I cannot hear sound. I only measured it: length, loudness of each part, no silent gaps, and the waveform. The owner must listen for the mood, and for any sung sound, which the plan forbids but which I cannot test.
- Phone speaker check: with everything under 300 Hz removed, the first 22 seconds lose only 3.5 dB. So the music does not vanish on a small speaker, and the level stays.
- Cost: 468 ElevenLabs credits for the one track (the count went from 69,734 to 70,202).
- Rights: check the ElevenLabs music terms of the plan before a paid placement.

## The presenter ad, fourth cut: no tag, lively music (2026-12-12)

The owner heard the third cut and asked for two changes. The file is `design/ad/ugc/out/akidev-ugc-v4.mp4`.

- Removed: the small "AI presenter" line on the two face clips. The owner decided this, and said the note that the person is made goes in the post description. So the earlier entries that say "each face clip carries an AI presenter line" are no longer true for this cut.
- Still the owner's job at upload: the description note, and the AI label switch of TikTok and Instagram. Basically, the film itself now says nothing about it.
- Changed: the music. The first track was too calm. The new one (`eleven/music.mp3`) was asked for with drums and claps from the first beat, a bouncy bass and a bright hook, at about 120 BPM. The waveform shows a steady beat from 0 seconds to about 32.3 seconds, then one sound that rings out to the end of the film. I did not hear it.
- This time I gave one plain text and a length, not a plan of three parts. The plan was the thing the model did not follow last time, and one steady groove needs no parts.
- Level: 8 dB under the voice, not 11. A lively track that is too quiet just sounds like noise in the next room. The whole film still measures -17.0 LUFS with a peak of -1.2 dBFS.
- Changed after the owner listened: 8 dB under the voice was too loud. The music went to 13 dB under (`out/akidev-ugc-v5.mp4`), and the owner said that was still too loud. It is now 20 dB under (`volume=-24.5dB` in `cut.sh`), and the file is `out/akidev-ugc-v6.mp4`. Nothing else changed.
- The first track is kept as `eleven/music-soft.mp3`. To go back, name it `music.mp3` and set `volume=-13.5dB` in `cut.sh`.
- Cost: 468 ElevenLabs credits (the count went from 70,202 to 70,670).
- Not verified: sound. The owner must listen for the mood, for any sung sound, and for whether the voice is still easy to follow over the drums.

## The presenter ad, final face clips (2026-12-12)

The owner said the face and the voice are good, so the two face clips were made again at full quality. The file is `design/ad/ugc/out/akidev-ugc-v7.mp4`.

- Chosen: HeyGen Avatar 6, the full model of the same family as the draft ("Avatar 6 Turbo"). Same picture, same two voice files, same motion text, 1080p. Basically, the draft was the cheap preview of this exact model, so the final looks like the draft the owner approved, only cleaner.
- What changed in the picture: finer hair and sharper eyes, seen in a side by side crop of the same frame. The acting is close to the draft but not the same, because each run moves a little differently.
- What did not change: the length of each clip (5.48 s and 3.96 s) and its sound (-18.4 and -17.8 LUFS, the same as the drafts). So no time in `index.html` and no gain in `cut.sh` had to move.
- Rejected: 2K. The film is 1080 by 1920, so 2K costs about 1.45 times more for pixels the film throws away. A different avatar model: it would change the look the owner just approved.
- The drafts are kept as `eleven/face1-draft.mp4` and `eleven/face2-draft.mp4`. In the flow, the new nodes are "Face 1 hook (final)" and "Face 2 turn (final)", next to the draft ones.
- Cost: 3,333 ElevenLabs credits (1,818 and 1,515), after the 50% launch discount. Full price would be 6,665.
- Checked: the film check gives 0 errors, the file is 33.6 s at -17.1 LUFS, and I looked at ten frames around both face clips and their joins.
- Not verified: sound, and how the mouth matches the words in motion. I only see still frames.

## The presenter ad, raw selfie look and the owner's own voice (2026-12-12)

The owner looked at `v7` and said the face clips look generated: the camera angle is too perfect and the acting is too big. They asked for something like a raw phone recording with small expressions. In the middle of that work they also asked for the voice to be made again with their own cloned voice (voice id `ZSdV2txqYI1DPJ2m7Dki`, "Dishant Instant"), in the most natural style. The draft is `design/ad/ugc/out/akidev-ugc-v8.mp4`.

- What real creator videos look like (frames from six TikTok videos): the phone is held low so the ceiling shows, the head is off centre or cut by the top edge, the light is dim and uneven, the room is messy, the eyes look at the screen and not the lens, and the face barely moves. The old picture was the opposite on every point: centred, tidy room, soft daylight, blurred background.
- Chosen picture: a new still, `eleven/presenter-raw.png`. Same man, but a low front-camera selfie in a messy bedroom under one ceiling bulb, hoodie, tired face, microphone pinched in his fingers. The old still was used as the reference so the face stays the same.
- Chosen video model: Creatify Aurora 2. I ran the hook line on two models with the same picture. HeyGen Avatar 6 keeps the camera locked (the background corner does not move in 8 frames) and the face came out half smiling. Aurora 2 moves the whole frame like a hand-held phone (the ceiling bulb drifts) and the frown fits the annoyed voice. A locked camera was the main thing the owner complained about, so Aurora won even though it costs about twice as much per second.
- Rejected: adding fake shake on top of the HeyGen clip in ffmpeg. Fake shake moves the whole picture as one flat sheet, and that reads as an effect.
- Chosen voice: Eleven v4 with the owner's voice, with small style tags like "casual, a little annoyed, talking to a friend" instead of "annoyed, fast" and "excited, smiling". Two takes per line. I cannot hear, so I picked the take whose pauses sit closest to the film's scene cuts (`vo1b`, `vo2b`, `vo3b`, `vo4a` in `eleven/own/`).
- The script lost one line that was already cut from the film: "It even reads your books aloud." So the app lines are now one clean take with one pause to split on.
- The film keeps every scene cut where it was. The voice is fitted to the scenes: the hook 2% faster, the problem line 5% faster, the turn at its own speed, the app lines 4.4% faster. The old voice ran 7% faster, so this one is closer to natural speed. Only caption times, the three promise chips and the end card moved (by up to 0.2 s).
- The smooth push-in on the face is gone. A slow zoom looks edited. Now there is one hard punch-in cut on "Again?!" and one on "That is why", like a phone edit. The punch-in now grows from lower in the frame (`transform-origin: 50% 55%`), because the head sits lower in the new picture and the old point pushed the mouth into the caption.
- The clips are 720p drafts (the film is 1080 wide, so they are scaled up). The soft look fits a phone recording, so 720p may be good enough for the final. That is the owner's call after they see it.
- Cost of this round: 1,036 credits for four pictures, 909 and 1,781 for the two-model test, 694 for the eight voice takes, 1,781 and 1,188 for the two face clips. That is 7,389 ElevenLabs credits. The 1,781 Aurora test clip was made on the old voice, so the voice change threw it away. The TikTok lookups cost about $0.006.
- Checked: both clips carry the take I expected (same pause times as `vo1b` and `vo3b`), each voice part measures -17 LUFS within 0.3, the film check gives 0 errors and 2 layout warnings (the boxes of `c2` and `c15` reach the right edge that TikTok keeps free, the words are inside), and I looked at stills of every face caption and every changed caption.
- Still too big, by my own stills: the brows and eyes on "Again?!" (about 4.6 to 5.3 s) and the full grin on "That is why Akidev exists" (about 12.7 to 14.9 s). The owner asked for small expressions, so these two moments are the first thing to judge.
- After the render, two captions were trimmed in `video/index.html` so they end on their scene cut (`c13` and `c15`). `v8` was rendered before that, so the next render shows it.
- Not verified: sound. Nobody has heard the new voice in the film yet: the read, how "Akidev" is said, and how the mouth matches the words in motion.

## Picks: what people talk about (2026-12-13)

A daily job (in the `manga-sources` repo, `recs/`) reads Reddit threads and Instagram reel comments, finds the titles people recommend, and publishes a signed `picks.json` next to the Akidev source list. The manga apps show it. Plan and research are in `docs/plans/RECOMMENDATIONS_PLAN.md`.

- **Only for people who added Akidev's own list.** The test is that a saved list has an address starting with `https://sources.akidev.live/read/v1/` (`picks::AKIDEV_LIST`). Basically, if you never added it, the button is not there and the app never asks for picks. Alternative rejected: "any source installed", because then people with their own lists would see Akidev's picks and the app would call our server for them.
- **The key is written into the app.** `picks::KEY` is the public half of the picks key. We did not take the key from the list's own index, because a key that a file names for itself proves nothing. The cost: a key change needs an app update. The secret half is in GitHub secrets (`PICKS_SIGNING_KEY`) and in `.secrets/picks.key` (git ignores it). It is not the manga source key, because this job reads text from strangers.
- **Checks in the core, once.** `crates/manga/src/picks.rs` checks the signature, the schema number (1) and the size (256 KB). It then drops what a person should not be shown: a cover that is not on `anilist.co`, a link that is not https on `reddit.com` or `instagram.com`, a title with no text. The apps trust the core and do not check again.
- **Kept copy.** The last good file is kept in the existing `listing` table (source `akidev-picks`). A copy under six hours old is used with no network. If the network fails, any kept copy is shown with an "offline" note. Removing the Akidev list deletes the kept copy.
- **One matching rule.** The apps search each installed source with the title and accept a result only if `title_matches` says so (letter-pair likeness 0.8 or more against the title or any other name). The job uses the same test. Alternative rejected: each app writing its own matcher.
- **Four lists, not one.** A single top list showed the same famous titles every day. The job makes: new, being read now, most talked about this week, hidden gems. Titles with 150,000 or more AniList readers are in none. Complaints add no score (the model gives each title a stance).
- **A source with no match is hidden** on the title page. Seven lines of "No results" was noise. If no source has the title, one empty message shows with a button to Sources.
- **The icon** is two chat bubbles (`chats` in `design/icons`), one closed and one open, with its own move. It stays visible in the all-sources search, unlike the filter icon.
- **Screen name:** `PicksScreen` in Swift, because the Rust record already has the name `PicksView`.

## Picks: the title page and the list screen, redesigned (2026-12-13)

The first versions of both pages looked bad (the owner said so, twice). Each got a research pass: Dribbble and Behance, real apps (Webtoon, Apple TV, AniList, Netflix and more), and Apple, Material and NN/g guidelines. The notes and the exact numbers are in `docs/plans/RECOMMENDATIONS_PLAN.md`. All sizes there are estimates from screenshots.

- **Title page copies our series page.** Big cover with a fade, one main action, four facts in one card, a synopsis, why people talk about it, and where you can read it last. Why: the owner's own series page already looks right, and the research said the same thing.
- **The main button must not change under a thumb.** It locks when the best exact match comes from a source that has no higher-ranked source still searching. Alternative rejected: lock at the first answer. That gave a different source on every open.
- **One matching rule, in the core.** `picks::classify` takes labels like Volume or Official out of a source's title, treats a different trailing number ("Doom Breaker 2") or a colon subtitle as another work, and says exact or close. Both apps use it. The colon rule is a guess and needs testing on real titles.
- **The list screen has four shapes, one per list:** a hero carousel for new, wide cards for now, a ranked list in one card for the week, a poster shelf for gems. Why: "every row looked the same" was the main fault. Rank numbers appear only in the week list, because that list is sorted by score, so the rank is honest.
- **Sources are plain text** (`r/manhwa · Instagram`), no Reddit or Instagram logos. The core builds the line once (`picks::from_line`). No comment text and no user names, ever.
- **Cover size.** The job now takes AniList's `extraLarge` cover (460 px). Our first idea, swapping `medium` for `large` in the address, broke 6 of 48 covers (that file does not exist). The job's saved titles carry `v: 2` so older ones are asked again once.
- **Left out on purpose:** rank-change arrows (we keep no yesterday list), thread quotes, view counts, "See all" screens, dots on the carousel, a coloured band.

## Usage reports in the phone apps (2026-12-14)

Both phone apps now send anonymous usage and crash reports through PostHog, behind a switch in Settings. This is step 2 of `docs/plans/POSTHOG_MOBILE_PLAN.md`. Only the wrapper, the start-up and the switch exist so far. No event beyond `app_opened` is sent yet.

- **On by default, with a switch to turn it off.** The owner asked for a switch that explains why we collect. We chose on-by-default, because a default-off switch would give us almost no data. The copy says what the reports are for and what they never hold. Alternative rejected: ask on first launch. It adds a screen before the person has seen the app.
- **Flags are not analytics.** The owner said flags must not be opt-out, so What's New can still reach everyone. The SDKs already work this way: opting out stops events and surveys but not flags. We proved it on both platforms. The Settings footer tells people that the app still asks for news about new versions, with only its install id.
- **Settings is the one truth for the choice.** Android never lets the SDK save the opt-out (`persistOptOut = false`) and passes the choice at every start. On iOS that setting is private, so the app syncs the SDK to Settings right after `setup`. Alternative rejected: use the private setting. It has no stability promise.
- **A build with no token never reports.** The token is not a secret, but a debug build should not add events to the real project. So the token comes from the build environment (`POSTHOG_TOKEN`) and an empty one makes every call do nothing.
- **Nothing automatic.** Screens, lifecycle, taps and deep links are off, there are no person profiles, and `disableGeoIp` is on. We send named events with counts and kinds only. Never search words, typed text, titles the person typed, or file paths.
- **iOS keeps the SDK in its own package target** (`AkiAnalytics`, in `Packages/AkiManga`), with only the `Surveys` trait. That kept session replay and the crash reporter out, which saved 557 KB. Size cost measured: +341 KB on Android and +740 KB on iOS.

## Analytics: one map, generated functions, one send function

Basically, every analytics event lives in one JSON file, `content/analytics/events.json`. It lists the fixed values (enums), the buckets, the screens and each event with the apps that send it and the inputs it takes. `python3 content/analytics/generate.py` turns it into typed code for iOS, Android, web and desktop, plus `docs/analytics-events.md` for people. App code calls `Events.chapterStarted(...)` or `events.titleOpened(...)`. It never writes an event name as a string.

Why this way: a typo in a name or a value outside the list now fails to compile, so the data stays clean. A new screen means one line in the map, and all four apps get the same name. We rejected hand-written wrappers per app, because names drifted between iOS and Android within days. We also rejected a runtime check, because a mistake would show up only in PostHog.

Trade-offs: the map is one more file to edit, and a few names changed to fit all apps (`where` became `place`, the web search event is `site_search_done`). Every input must be an enum, bool, number, bucket or a short `code` with a note, so free text cannot be sent by mistake. `content/analytics/check-events.sh` fails if app code sends a string name, and `generate.py --check` fails if a generated file is old.

Streaming apps keep the privacy page as the limit. Web does not pass `title_id` on its events on purpose, even though the shared playback events allow it, because web stays away from a viewing record.

## Akidev's source list now follows the list (2026-12-14)

Basically, a phone that added Akidev's own source list used to keep exactly the sources it got that day. The list is edited all the time (a site dies, a new one is added), and the phone only ever updated the versions of what it already had. So a new source never came, and a dropped one (Flame Comics) stayed forever.

- Chosen: on every sync, `Engine::update_sources` also calls `mirror_list` for Akidev's list. A source the list gained is installed. A source the list dropped is removed. The owner picked this over "add new, keep dropped" and "only show a badge".
- Akidev's list is `https://sources.akidev.live/read/v1/`, or the GitHub repository it is published from (older apps added that one). Every other list a person adds works as before: versions only. (Changed on 2026-12-28, see below.)
- A source a person removed by hand is not put back. The engine keeps the ids the list offered at the last sync (a `listing` row named `akidev-list-seen`, with the list address as its kind). Only an id that was not in that record counts as new. The very first sync has no record, so it counts everything as new once.
- Adult (18+) sources are never installed by the sync, as with the "Add Akidev sources" button. They stay a choice the person makes.
- A list with no sources is treated as broken and changes nothing. A list that cannot be reached or does not verify is skipped, as before. So a server problem cannot empty the phone.
- A source that fails to install is not marked as seen, so the next sync tries again. A source that needs a newer app fails the same way, and installs after the app updates.
- Removing a source keeps the person's library rows, history and downloads. The series just have no source until the person moves them (the Migrate screen) or deletes them.
- When it runs: at app start (as before), on pull to refresh, and now when the Sources tab opens. The tab check waits ten minutes after the last one, so switching tabs does not ask the network each time.
- Reports: the existing `sources_updated` event now counts every id that changed (updated, installed or removed). No new event, because the person does no new action: the sync has no screen of its own, and the Sources tab already sends its screen event.
- Rejected: a flag on each list saying "mirror this one". It would need a new field on both apps. The list address already says it.
- Trade-off: a source that was dropped by mistake is removed from every phone on its next sync, and comes back on the sync after it returns to the list. The signed list and a short cache time (60 seconds) keep that window small.

**Every list is followed, and not only at a cold start (2026-12-28).** The owner published a new Arena Scans and four new sources, and had to update by hand. The sync above was there, but it missed cases:

- **It ran only when the app's process started.** Phones keep an app in memory for days, so opening it again checked nothing. Now coming back to the app also checks, at most every ten minutes. A check that reached no list does not count, so a start without network is tried again at the next return.
- **A list that was removed and added back was no longer followed.** Removing a list cuts its sources loose, and adding it again did not take them back, so they showed "Update" but never updated. Now a source with no list whose file is exactly the one offered is taken back. Pasted sources never match, so they stay the person's.
- **A new theme version reached nobody** until one of its sources also got a new version. Now it does. It goes by version, not by hash, because two lists can each have a theme called `madara` and would take turns replacing it. A theme that would break an installed source on this app version is not taken.
- **The same version with another file** now counts as a change.
- **Every other list adds and removes too**, by the owner's choice (before: versions only). What a list offers on the day it is added stays the person's choice. Only what it gains later is installed. Adult sources are never installed by the sync.
- **The key is checked in the sync.** The list's page refused a list signed with another key, but the sync did not look. It matters more now that a list can add sources.
- Trade-off: a list a person added can now put new sources on the phone without a tap. It could already change every source it had, so this is not a new kind of trust. Reads of `index.json` also go up (a return to the app can read it), so `sources_index_fetched` counts opens, not only cold starts, from this version on.

**The Continue pill stays on one line (2026-12-14).** The series page pill ("Continue · Chapter 76 · The Awakened Guardian of the Forest") wrapped to two lines when a chapter name was long. `AkiButton` has a new `lines` option, and that pill uses `lines: 1`, so the end of the name is cut with "…". At the biggest accessibility text sizes on iPhone the limit is lifted, as for all text, so the full name still shows. Rejected: shortening the label to "Continue · Chapter 76". Some sources have no number in the name, so the number alone would say less.

## Start-up speed: what was slow and what we fixed (2026-12-14)

Basically, we measured the start before changing anything, found that most of the wait was not PostHog and not the list sync, and fixed the three things that really cost time. All numbers are from the Android emulator and the iOS simulator, with a library of 300 series and 50,000 downloaded pages. No real phone was used, so only the before and after are fair to compare. The size of the Android app did not change: `app-release.apk` is 20,680,671 bytes before and after.

- The big one: `downloads::clear_unfinished` ran at every start and looked at every downloaded page. It only needs to remove half-written chapter folders (`<chapter>.part`), and those sit beside the finished chapters, three levels down. It now lists only those levels and never opens a chapter. With 50,000 pages, the engine start fell from 258–274 ms to 25–46 ms on Android (`Engine(...)` timed in the app). On iOS it fell from 488–827 ms to 10–12 ms. On the Mac, a 90,000-page tree went from about 300 ms to about 4 ms. The cost grew with every page a person downloaded, so heavy users gained the most.
- PostHog start-up moved to one background thread on Android (`Analytics.kt`). It cost about 24 ms on the main thread before the first screen. Now it costs about 1 ms. Events still arrive, in the same order, because one thread does all of them.
- The first `updateSources` call now runs on the IO thread on Android. Its first call built the network client on the main thread (about 50 ms in the trace).
- Whole-process result on Android (Perfetto trace, `Application` code on the main thread, 5 cold starts each): about 350–380 ms before, 92–139 ms after. The first frame itself did not get faster in the emulator, because its time is spent on the emulated graphics card, not the app.
- PostHog's real price is small. Against the version before PostHog, the start was about 30–45 ms slower (about 5%) and the app was about 540 KB bigger. We kept the SDK.
- Rejected: moving `clear_unfinished` to a background thread. A running download could have its `.part` folder deleted by it. Listing fewer levels is safe and fast.
- Rejected: regenerating the baseline profile now. The compile-mode test showed little difference, and the old profile still helps. It stays a later job.
- Not done: the library query (about 12 ms) and the other start work on the main thread (about 50 ms). Both are small next to the first frame.
- Not measured: iOS PostHog start-up, iOS scrolling, and anything on a real phone.

## Start-up speed on iOS, and the broken picks loader on Android (2026-12-14)

Basically, we measured the four things we had skipped, and fixed the loader that looked broken.

- Android picks loader: the screen gave the spinner a minimum height of 200 dp, and the spinner draws itself at 24 dp. The height won, so the spinner became a thin tall oval at the top left. It now sits in a box with that minimum height, centred. Other screens already did it this way. iOS shows a skeleton there, so it had no such fault.
- iOS PostHog: `Analytics.start` took about 22 ms on the main thread, as on Android. Every call into the SDK now goes through one serial queue (`live.akidev.analytics` in `Analytics.swift`), so the first screen does not wait. The calls run in the order they were made, so nothing is lost. The main-thread cost is now about 0 ms, and a fake server saw the config, flags and events requests at every start. The gain is small, and it is inside the noise of the first-frame stall.
- iOS `updateSources` at start: it does not block the main thread. The main thread stalled the same way with and without it (3 to 4 stalls, about 500 to 590 ms in total, in 5 runs each). So no change was made.
- iOS first frame: the main thread is busy for about 450 to 510 ms in one block right after launch. A 4 second sample shows it is SwiftUI laying out the first screen. We did not find one view to blame, so we did not change it. This is the biggest iOS cost left.
- iOS scrolling: 8 swipes on Discover gave one stall above 16 ms (41 ms, on the first swipe). On the simulator it is smooth.
- Not done: a real phone. The simulator uses the Mac's processor and graphics, so it is faster than a phone.

## The manga privacy page now says the apps send usage reports (2026-12-15)

Basically, the page at `akidev.live/manga/privacy` said the phone apps collect nothing and have no analytics. Version 1.12 sends anonymous usage reports through PostHog, so the page, the app page and the Play listing text were wrong. We fixed the words, not the code.

- The page now says what is sent (counts, kinds, on or off values, timings, plus app version, system version, device type and time zone), the random install number, and what is never sent (search words, titles, source names, links, typed text).
- It names the Settings switch, says it is on by default, and says the news-about-new-versions request still runs with the switch off.
- Crash reports: Android sends them (error type, message, place in the code). The iPhone app sends none of its own yet. The Settings text says "crash reports", so this is still open for iPhone.
- `apps/web/src/app/app/page.tsx` and `content/manga/store/android/LISTING.md` lost "no analytics". "No tracking" stays, because the app does not follow people across other apps or sites.
- Not done by this change: the App Store privacy answers and the Play Data safety form. Only the owner can edit them in the two consoles.
- Open question: an Android crash message can contain a source address, which goes against the rule that the manga apps never send source names. The reports should be scrubbed, or crash capture turned off.

## Crash reports drop the error message, and the Settings text says only what each phone does (2026-12-15)

Basically, two things were off. An Android crash report carries the error message, and a message can hold a source address or a file name. That breaks the rule that the manga apps never send those. And the Settings text said "crash reports" on both phones, but the iPhone app sends none.

- **Android filter.** `Analytics.kt` adds a `beforeSend` hook. For a `$exception` event, `withoutCrashMessages` deletes the `value` (the message) from every item in `$exception_list`. The error type, the module, the stack and the mechanism stay. Three unit tests in `CrashScrubTest.kt` cover it.
- **Proof on a real crash.** A debug build on the emulator threw an error with a fake source address in its message. The fake PostHog server got a `$exception` event at level `fatal`. Its items held `mechanism`, `module`, `stacktrace`, `thread_id` and `type`. There was no `value`, and the fake address was nowhere in the event. The temporary test code is removed.
- **New finding: Android sends no crash reports today.** The Android SDK asks PostHog's config if crash capture is allowed. The real project answers `autocaptureExceptions: false`, because `autocapture_exceptions_opt_in` is off in the project settings. The SDK then logs "Exception autocapture is disabled" and installs nothing. So the filter guards a path that is closed for now. It matters the day someone turns on Exception autocapture in PostHog.
- **Settings text.** `reportsSwitch` is now "Share usage reports". The shared footer no longer promises crash reports. A new key, `reportsCrashesAndroid`, adds one sentence that only Android shows: it also sends the error type and place in the code, never the message. This follows the `fontNameIos` and `fontNameAndroid` pattern of one key for each phone.
- **Privacy page.** `apps/web/src/app/manga/privacy/page.tsx` uses the new switch name, and its Crash reports section says the message is never sent.
- **Rejected:** turning crash capture off on Android. It would have removed "Crash logs" from the Play Data safety form and restarted the Play review a third time. Turning crash capture on for iPhone: it needs the same filter, brings back the crash library (about 557 KB) and adds "Crash Data" to the App Store answers.
- **Not done.** The privacy page change is not deployed until it is merged. The Play Data safety form still lists "Crash logs", which stays true once Exception autocapture is on. Turning it on is a PostHog project setting that only the owner changes.

## What's New for 1.12 and the first survey, both run from PostHog (2026-12-15)

Basically, both can now change with no app release. We write them in PostHog, and the apps read them. This is what we chose and why.

- **What's New is two flags.** `whats-new-android` and `whats-new-ios` are remote-config flags. Each holds one JSON payload with `version`, `new` and `missing`. The 1.12 payload has four items for people on 1.12 and three for people on an older build. Apps older than 1.12 have no What's New code, so they show nothing. We read the real flags endpoint to check the payload.
- **The survey is a normal PostHog survey.** It is named "Reader feedback, version 1.12". It has a five-face rating, "What do you read most?" and "What should we improve first?". The last two are choices, so nobody types. That keeps the privacy page true. It is a popover that runs once. It starts after the event `chapter_finished`, and it waits 14 days before another survey. It stops after 250 answers.
- **"After 3 or 4 reads" is not possible without an app release.** PostHog cannot count events for one install, because we keep no person profiles. The mobile SDK has no count trigger either. So the survey starts after the first finished chapter. If we want a real count, 1.13 adds a reads number to `chapter_finished`, and the survey then filters on it in PostHog.
- **Rejected: a filter on the length of the read.** The idea was to count only reads of a minute or more. The mobile SDK supports it, but the PostHog tools drop that filter when they save the survey. The survey now starts after any finished chapter. We can add the filter later in the PostHog screen.
- **The hidden targeting flag.** PostHog makes a flag for each survey, such as `survey-targeting-...-custom`, and the SDK shows the survey only if that flag is on. A draft survey has no such flag in the answer. It appears when the survey launches. A test server must serve it, or the survey never shows.
- **Not built:** a delay before the sheet opens. Our survey sheet ignores PostHog's "popup delay" setting, so it opens at once.

## Events for why people leave Welcome and why chapters are not finished (2026-12-17)

The numbers said 79% of new readers add the source list but only 25% finish a chapter, and they could not say why. So we added events that show where the wait or the failure is.

- **What we chose.** Two events on Welcome (`welcome_action`, `welcome_install_done`), a `failure` kind on the source events, and two on the reader (`chapter_first_picture`, `chapter_left`). All values are fixed lists, counts or buckets. No titles, no source names, no text.
- **Why `chapter_first_picture` and not the time to the page list.** The wait the person feels is the first picture, not the list of addresses. The list can also come from memory and look instant. A picture result is reported by the picture component, so the reader counts what is really on screen.
- **Why `chapter_left` is sent from the close buttons on iOS.** The reader view disappears when a sheet opens over it, so `onDisappear` sent four events in the first test. The close buttons send one. On Android the reader screen leaves the composition only when it closes, so it sends from there.
- **Alternatives rejected.** A scroll event every few pages (too many events), and sending on app background (a person who presses Home and comes back would count as left). The cost: a person who presses Home and never returns is not counted. We read that group as started minus finished minus left.
- **Trade-off.** `failure` still says `other` for most errors, because the Rust error holds only text. Fixing that is a separate change.


## The bookmark icon says more, and a mark never hides (2026-12-18)

A Play review said the bookmark feature "sometimes doesn't work". We ran the Android app on the emulator against a small test site and found two real causes. We did not prove that either one is the reviewer's cause.

- **What we chose for the icon.** The reader's bookmark button is now yellow when any page of the chapter is marked. It shows a solid bookmark when the page on screen is marked, and an empty bookmark when another page is marked. Before, it went back to plain as soon as you scrolled away from the marked page, so a mark looked lost. The tap still marks or unmarks the page on screen, and its label still says which.
- **What we chose for the list.** The Bookmarks tab now shows every stored mark. If the site no longer lists the mark's chapter, the row says "Chapter not in the list". It cannot be opened, but the trash button still removes it. Before, the query joined marks to the chapter list, so a mark whose chapter the site had dropped or renamed was kept in the database but never shown.
- **This reverses an earlier choice.** The old code hid such marks on purpose ("it could not be opened"), and two tests said so. We changed both tests. The trade-off: right after a restore from a backup, before the chapters are fetched again, marks show as "Chapter not in the list" for a moment, and then get their names.
- **Alternatives rejected.** A "Page marked" note on save (no toast component exists in either app, and the icon change already shows it). Keeping dropped chapters in the chapter list just because they have a mark (it fills the list with chapters the site does not have). Changing the `Bookmark` type in the engine (the number and title were already optional, so no new bindings were needed).
- **Not done.** The "Add to library" button on the series page uses the same bookmark icon. It may confuse people, but we did not prove it, so we left it.


## Faster series open and source list sync (2026-12-18)

People said the Sources pull to refresh takes a long time, and that manga and manhwa feel slow. We timed the real engine against the live list and the live sites on one Mac, in a release build. We found three real causes in the engine. The sites themselves are the rest of the wait, and we cannot change that.

- **A page asked for twice at once is fetched once.** For mangakatana, demonicscans and arenascans, the series' details and its chapters are the same page. Both apps ask for both at the same moment, so the site was asked twice, and the second ask also waited its turn in the rate limit (1 request per second for mangakatana). Now `Fetcher::send` in `crates/manga/src/fetch.rs` keeps the plain GETs that are in flight. The second asker waits for the first answer and takes no turn. The answer is dropped as soon as it arrives, so a later ask is always a new request. Opening a series with 3,847 chapters went from 1.8 to 2.9 s down to 1.4 s for the first open, and from 1.85 s down to 0.6 s for the next one.
- **The list sync does its waiting at the same time.** `fetch_index` asks for the signature (`index.json.sig`) while it reads the index, not after it. `update_sources` reads every list at once. A theme is downloaded only if the phone does not already have it byte for byte (the index gives each theme's hash), and each theme is downloaded once, however many sources need it. New sources are installed at the same time. With nothing to change, a sync went from 0.49 s to 0.23 s (median). The first sync that installs 7 sources went from 3.6 s to 0.87 s (median). One run in several still had a network stall of 10 s or more, before and after. We do not know the cause.
- **A list of titles gives up after 12 seconds.** A site that connects and then says nothing held a Home refresh for the client's 30 seconds. `Source::list` now stops after 12 s with the same "could not reach" error. Details, chapters and pages still have the 30 s limit, because a very long chapter list can be slow. This is a test in virtual time (30 s before, 12 s now). We have not seen a hanging site on a phone, so this limits the worst case. It is not a measured gain.
- **Alternatives rejected.** More sites at the same time on Home (4 requests to 8 or 16): the three runs gave 2.8 s, 2.3 s and 2.0 s, but the noise between runs is about 0.6 s, so we cannot say it helps, and the limit of 4 keeps covers loading beside the lists. A burst of 2 in the rate limit: it would save about 1 s on a series, but the rate limit is a choice to be polite to sites, so that is a decision for the owner. Ending the Home pull spinner after the first screenful: it needs a change in both apps, and we have not measured the long wait it would hide.
- **Trade-offs.** A list that is not signed now gets one extra request for `index.json.sig` that returns 404. It runs at the same time as the index, so it costs no waiting. One failed page fetch gives the same error to both askers. The three errors the apps tell apart (`Challenge`, `Rejected`, `Unreachable`) keep their type. Any other error keeps only its text.
- **Not done, and not measured.** The index on `sources.akidev.live` is not cached by Cloudflare (`cf-cache-status: DYNAMIC`), so each index and signature read takes about 0.4 to 0.6 s before the first byte. A short cache in `workers/sources-analytics` would remove most of that. It needs a deploy of the worker, which also counts app starts, so we left it. The library check at start also uses the same per-site rate limit as browsing. We think it can make a browse request wait behind it, but we did not measure that.

## Picks job: JustOne and your Reddit account, no Perigon (2026-12-18)

Readers said "finding series" is their biggest problem, and that the picks were "good but not useful". We rebuilt how the daily job (`manga-sources`, `recs/recs.mjs`) finds posts. It is built and tested on this Mac. It is not committed or pushed yet. Plan and numbers are in `docs/plans/PICKS_SEARCH_PLAN.md`.

- **Reddit through your own account, Instagram and TikTok through JustOne.** Basically, we stopped paying for a search index and started reading the sites the way a person does. Reddit's "top of the week" list for each subreddit comes free through the Composio account, and the job picks the posts that ask for titles. JustOne gives the real Instagram search, hashtag pages and TikTok search, at about 1.4 cents a call (about 30 cents a day). Perigon is gone (its free credits end on 24 December), and so are X and the GetAnyAPI comment reads.
- **Why not Perigon for Reddit.** Perigon could sort by top this week, but it costs 3 credits a search and a paid plan is $25 a month with a "personal use" licence line. Composio's Reddit tool gives up to 100 posts a call for nothing. The trade-off is that Reddit answers 429 sometimes, so a blocked subreddit falls back to JustOne's Reddit search (7 posts a call, no sort).
- **A thread counts by the day it was written.** The old job dated a thread by the day it was read, so a year-old carousel read today looked "talked about this week". Now each thread saves `posted`. Recent posts feed all four lists. Old posts feed only the hidden gems and the genre rows, and they live longer in the state (60 days, 90 before they can be bought again).
- **Genre rows go in a second signed file.** `picks-genres.json` has one row of 10 titles for each of 16 genres. We did not put them in `picks.json`, because the live 1.12 Android app crashes on a list id that it does not know (`first { }` on the card tap). The genre of a title comes from AniList, never from the search words, so a search for "romance" cannot make a title romance. No app reads the file yet. That is step 2, app 1.13.
- **Titles in any script.** The match key now keeps letters and digits of every script, and AniList's native name counts. Before, a Korean or Chinese title became an empty key and never matched. A work with no English title is shown with the AniList synonym nearest to the name that people wrote (never the text of a post, which a stranger wrote), and its romaji stays in the other names, which the apps use to search. AniList tags are kept whole, because the block list (`exclude_tags`) must see all of them.
- **Old saved titles are updated in bulk.** The state in R2 holds every title in the old shape. `ensureMeta` asks AniList for 50 titles in one request (`id_in`), which costs one unit of the rate limit. In a test, 762 titles took 16 requests and 34 seconds. Asking one by one would take 28 minutes, and the first run on GitHub would not finish.
- **A time limit for matching.** AniList answers 30 requests a minute (a 5-alias request costs 5, so batching does not help). One thread can name 140 titles, which is 5 minutes. The job stops matching after 30 minutes. Items that are not read stay unread, so tomorrow reads them, and the titles found so far are cached. Items are read in turns (Reddit, Instagram, TikTok), so a big Reddit thread cannot use all the time.
- **Alternatives rejected.** JustOne for Reddit too (no sort or time control, so it finds old threads). Keeping Perigon as a fallback (you did not want the extra cost). Reading TikTok videos or reels with speech to text (the comments and the slides name the titles, and it costs more). A Reddit-only genre search with the genre word in the query (the search gives news and memes, so we take the genre from AniList).
- **Trade-offs.** TikTok links are dropped by the live apps (they open Reddit and Instagram links only), so a TikTok-only pick shows no "why" row. TikTok brings many BL and romance posts. We did not block Boys' Love. This is an open choice for the owner.
- **Not verified.** Whether the new search finds the posts you see in your own feed (your 10 links never came). A run on GitHub (the workflow was edited and not run). Real phones. Days with Reddit blocking us.

## Genre files: one file for each genre (2026-12-18)

The first version put all 16 genre rows in one file, `picks-genres.json` (210 KB, 10 titles each). We wanted 30 titles for each genre. That is 460 KB, and the apps accept 256 KB for a file. So the genres went into separate files. Plan and numbers: `docs/plans/PICKS_SEARCH_PLAN.md`. Not merged yet.

- **One signed file for each genre, and an index.** `picks-genre-<id>.json` has the same shape as `picks.json` with one list. So the apps in 1.13 read it with the code that reads `picks.json`, and only the address changes. A phone loads about 35 KB for the genre that a person opens, not 460 KB. The index `picks-genres.json` (schema 2, no picks) lists the genres. We kept the name of the old file, so the old 210 KB file is not left on R2. No app reads it, so this breaks nothing. The old apps refuse a schema 2 file.
- **The genre id is inside the signed text.** A signature does not tie a file to its address: the signed romance file passes at the address of horror too. With the id inside, the app can compare `lists[0].id` with the genre it asked for. App 1.13 must do this check. We tested only that every file is read by the real picks code and that its id matches the index.
- **The index goes last.** A reader that sees a genre in the index finds its file. It can see an old index with new files for a moment, never the other way.
- **30 titles come from the pool, not from new searches.** Measured on the saved state (732 titles): every genre already had 37 or more titles, so every genre reached 30 at no cost. The thin genres are weaker: Isekai, Thriller, Sci-Fi and Slice of Life have only 15 to 16 of their 30 titles in two threads or more. The dedicated search only improves that.
- **The dedicated search is Reddit only, with small threads, about the genre.** The TikTok test rests on one genre (Sports), so it is not proof for all genres. A test on Sports with TikTok and threads of 30 comments or more: 9 JustOne calls, 66 seconds, no new Sports title. Reddit gave no thread, because the genre threads there have 5 to 27 comments. TikTok gave unrelated posts. Then Reddit only, threads of 8 comments or more: 2 calls (3 cents), 1 to 3 minutes, and Sports went from 41 to 47 known titles (19 to 23 in two threads or more), Isekai from 37 to 41 (15 to 16). That is small but real, and it is cheap. Many threads from r/MangaRecommendations were about other things ("Romance manga recommendations!" for Sports), so a thread is kept only when it says the genre in its title or text. TikTok is out of the genre pass, and the daily run does 3 genres (the ones searched longest ago), about 4 cents a day. Of the 480 title slots in the 16 files, 241 are different titles: about half repeat across genres.
- **Alternatives rejected.** One file with 30 titles for each genre (460 KB, over the limit). A smaller number of genres (you asked for all). A TikTok search for each genre (no new titles in the test). A big fill run for all genres before it was measured (the daily rotation does the same in 6 days, and the gain is small).
- **Oldest first, not by the day of the year.** The old rotation took 2 genres by the date. If the time was up, the genres that were cut were skipped the next day, and a search of yesterday gave the same threads. Now each genre saves the day it was last done, and the one searched longest ago comes first. A genre is done only when every thread of it is marked as read in the state (a thread with no comments read, or a failed lookup, is not). The number of searches made for the genre picks the next pair of subreddit and word, so the same search is not made again before all 8 pairs were used.
- **A read ends before its thread is forgotten.** An old (evergreen) thread was kept 60 days but marked read for 90. For 30 days its titles were missing, and it could not be read again. Now a read of an old thread ends after 55 days. A test keeps this rule.
- **What is measured, and what is not.** The 30 titles for every genre are measured on a saved local state, not on the live state: the first GitHub run prints "titles known" for each genre. The rotation starts with Action, Adventure and Comedy, which are the fullest genres, so the first days change little. The thin genres (Isekai, Sports, Horror, Thriller, Sci-Fi, Slice of Life) wait 3 to 5 days, unless they are asked for by hand. The log now says how many new threads each genre got, so the first cycle shows if later passes still add titles.
- **Trade-offs.** The 30 titles are ranked by how many threads name them, old threads included, so a title in one big thread can sit above a title in two small ones. About half of the thin genres are in one thread only. The files are not yet read by any app, so this is not tested on a phone.

## The picks page: genre pills and a refresh on every open (2026-12-19)

The picks page has one row of pills now: "Top picks", then the 16 genres from `picks-genres.json`. Top picks is the page as it was. A genre is one ranked list of up to 30 titles. The pill names the genre, so the list has no heading of its own.

- **One row, not two.** The first version had the genre pills and the kind pills (All, Manhwa, Manga) under them. You said two rows is too complex. Netflix's iPhone app and the Material and Mobbin chip guides all use one row, so the kind pills are gone. 47 of 48 picks are manhwa, so the filter did almost nothing, and each card already says its kind. If you want it back, the plan is a small menu at the end of the header, not a second row.
- **Show the kept copy, then ask.** Opening the page shows the kept lists at once, even an old copy. Then the engine asks the network. Only a file with a newer date changes the screen, so a check that finds the same file moves nothing. A check that fails says nothing when a copy is shown. A skeleton shows only when nothing is kept.
- **The five-minute rule lives in the engine.** `picks_refresh` makes no call when the last good check is under five minutes old. The site keeps a file for five minutes, so nothing newer can come before that. One rule in Rust serves iOS and Android, and coming back from a title does not ask the network again.
- **A genre loads when you pick it.** Only that file is fetched, not all 16. If the genre index is missing, the pill row is hidden and the page works as it did before.
- **A genre file is checked twice.** The signature, and then the id inside: the file must hold exactly one list, and its id must be the genre that was asked for. A signed romance file served at the horror address is refused. A genre id is only letters, digits and dashes, because it goes into an address.
- **Changed on purpose.** The header says only "Updated 25 minutes ago". The old "From Reddit and Instagram" line wrapped to two lines, and each row already says where people talk. The "You are offline" line is gone too: a failed check is silent now. The engine call `picks(force)` and the `offline` field are removed, and so are the kind copy keys and the event `picks_kind_filtered`.
- **Events.** New `pick_genre_chosen` with a `genre` from a fixed list (16 genres and `other`, never the raw id). `pick_list` gets the value `genre`, so a title opened from a genre list is counted. `picks_refreshed` lost its `cached` property. Android always sent false, and iOS sent the offline flag, which no longer exists because a failed check is silent. Dashboard tiles that split by `cached` get no data from 1.13. A background check sends nothing.
- **Alternatives rejected.** A drop-down for the genres (hides 16 choices behind a tap). A grid of posters for a genre (new component, and the ranked list already exists). A spinner while the background check runs (the "Updated" line and the swap already say it).
- **Trade-offs.** The kind filter is gone, so there is no way to show only manga until the menu is added. Each open of the page can make up to three small calls (lists, genre index, chosen genre), but never more than one set in five minutes. Android keeps the page composed under a title, so it asks once when the page opens and not again on coming back.
- **Not measured.** The old copy on screen before the swap (the screenshot tool waits about two seconds, and the refresh is faster). Large text, a small phone and Reduce Motion on iOS. A real phone.

## The picks page: one list, one shape (2026-12-19, iPhone and Android)

You said the picks page looked too complex. I looked at what other apps do before changing it. I read about 20 Google Images result pages. I opened large previews of six real apps: the Threads trending list, Letterboxd "Popular this week", the Apple TV "Top Chart" shelf, the Apple Music Top Charts rows, the Apple Books "New & Trending" shelf and the Yahoo and Artifact news feed. I also opened two Dribbble shots (a smart-home app and a comics reader) and two Behance case studies (Manga Central and Shoujo Pop, which compares Shonen Jump and Webtoon). Behance's own search gave the same unrelated result list for every query, so Behance projects were found through Google (`site:behance.net`). The Behance case studies are about problems and users (too many ads, a wish for filters), not layouts. The layouts that count came from the six real apps.

Basically, every real app uses one repeated shape with very little text. The old page had four shapes (a big blurred card, a wide card, a card with a ranked list inside it, and a tall poster), a hint sentence under each heading, and five or six facts on each card.

- **One row of pills, one list.** The first four pills are the lists from `picks.json` (New, Right now, This week, Hidden gems), in the order the file gives. The genres come after them in the same row. Tapping a pill changes the one list under it. There is no "Top picks" page that stacks four lists.
- **One flat row.** A number, a cover (72 wide), the title (up to three lines) and one quiet line: `Manhwa · 12 threads`. No card, no badge, no score, no summary, no subreddit. A hairline sits between rows. The title page has the rest.
- **One quiet line under the pills.** It says what the list is ("Ongoing titles with the most talk in the last 7 days."). It reuses the hints that were already written. A genre has no line, because its pill already says it.
- **No skeleton, and the app's own ring.** `AkiPicksSkeleton` is deleted. The page opens with the kept copy. If there is none, or a genre was never opened, the yellow ring the reader uses (`AkiOpeningLoader`) shows in the middle of the screen, over the page. It has no text, and a screen reader says "Loading". It is not the system spinner. If the network fails, the empty state with "Try again" shows. Nothing grey is drawn. A first open with nothing kept waits for the network, because the Home screen does not fetch the picks in the background.
- **Short names come from the app, the order comes from the file.** The app maps `new`, `now`, `week` and `gems` to short names. A list id the app does not know keeps the title the file gives it, so a new list in the file shows up without an app release.
- **Events.** New `pick_list_chosen` with a `list` from the fixed `pick_list` set. A genre pill still sends `pick_genre_chosen`. `pick_opened` keeps its list and rank.
- **Alternatives rejected.** A grid of covers only (Letterboxd): it loses the thread count and long Korean titles. A big lead card for number one (Apple Books): it brings the card back. A genre sheet behind a button (Netflix): it hides the genres, and you asked for them. A swipe stack of one pick at a time (a Dribbble idea): it is slow to scan twelve picks.
- **Trade-offs.** The number is the place in the list, which is by score, not by thread count, so a title with 7 threads can sit under one with 4. The page now shows no rating and no "where people talk" on the list. The kind filter stays gone.
- **Measured on the simulator.** The ring in the middle of the screen for a first open and for a genre that was never kept, the empty state after a failed load, and "Try again". I made the wait and the failure with a temporary code patch (removed again), because the real files load too fast to catch. Not measured: a real phone, Reduce Motion. 
- **Android has the same page.** The model keeps one `place` like iOS, and `PickRow` is one flat row (`PicksCards.kt`). It runs on the emulator with real data: the ring on a first open and on a never-kept genre, the failed states, a genre, dark mode, text at 1.4 times, a tap on a row and back to the same pill. The same temporary patch made the wait (removed again). Two Android details: `AkiOpeningLoader` got a `description` so a screen reader says "Loading" and not "Opening chapter", and the header needs a full-width frame, because in the loading state the page is only as wide as its content and the header sat in the middle. The old Hero, wide shelf, ranked card and poster shelf are deleted, and so are the copy keys only they used (`picksTop`, `picksCounter`, `picksShowAll`, `picksShowLess`, `picksBadgeNew`). Four older unused keys (`picksNotHere`, `picksOpenSources`, `picksFactThreads`, `picksOpenTitle`) stay, because they are not part of this change.

## The web player: speed, subtitle timing and the rest (2026-12-20)

The plan is `docs/plans/WEB_PLAYER_PLAN.md`. This is what was built from it in `apps/web`, and why.

- **Kept our own player.** Video.js 10 and Vidstack would need the watch party, the telemetry, the panels and the source switcher rebuilt on top of them. Everything missing was small to add to what we had.
- **Speed (0.5x to 2x), remembered.** Keys `<` and `>`, and a button with the speed on it. In a watch party there is no speed choice: the guest's player already runs a little faster or slower to close a gap (`player-party.ts`), and a viewer's own speed would fight that. Carrying the host's speed to guests would change the party protocol, which is also written in Rust (`crates/party`), so it was left out. The button is hidden in a party.
- **Subtitle drift, the main Reddit complaint.** A delay only fixes a constant offset. Each cue now becomes `time * scale + shift` from the times the file came with (`retimeCues` in `lib/subtitles.ts`), so a stretch can be undone and nothing piles up. Three ways to set it: a step (and the Z and X keys), four frame-rate fixes (25 and 23.976, 24 and 23.976, each way), and **two marked places**. For two places the viewer moves the subtitles until they match near the start and presses Mark, then does it later in the film. `twoPoint` works out the shift and the stretch from the two. The places must be a minute apart, or a small error would stretch every line. It is kept for each subtitle file.
- **Subtitle looks use the browser's own `::cue`, not our own layer.** Size, colour, box and height are four attributes on the player's frame, and `globals.css` turns them into styles. My plan said to draw the cues in a DOM layer. I dropped it: the browser's cues still show in iPhone's native fullscreen and in picture-in-picture, a DOM layer would not, and it is a lot more code. The cost is that ASS styling is still not drawn.
- **Picture in picture, and the lock screen.** A button and the `i` key (only where the browser says it can). The Media Session handlers (play, pause, back, forward, seek, next) call the same functions as the buttons, so a guest in a party still asks the host.
- **iPhone fullscreen.** `requestFullscreen` on a `div` does not exist on iPhone. The video's own `webkitEnterFullscreen` is used there, with the system controls.
- **Touch.** A double tap on the left or right third goes back or forward ten seconds. A double tap in the middle is fullscreen, as a double click is.
- **Keys.** `j` and `l`, `0` to `9` (jump to 0% to 90%), `Home`, `,` and `.` for a frame while paused (a 24th of a second, as the file's rate is not known), `c` for subtitles, `i`, `?` for a list. `End` is not there on purpose: it would finish the film and start the next episode.
- **The seek bar.** It shows the time under the pointer, and says "03:26 of 04:00" to a screen reader.
- **Memory.** Volume, mute, speed, subtitle look and the timing of each subtitle file are kept in the browser, and never sent.
- **Speed of the page.** The time and the seek bar moved into `player-timeline.tsx` and listen to the video themselves, so the 864-line player and its panels are not drawn again four times a second. hls.js gets `backBufferLength: 90` so a long film does not keep all of it in memory.
- **Not built, and why.** Audio track choice, subtitles from inside the file, ASS styling and chapters all need the server first. The server maps one audio track and drops the file's subtitles. In-file subtitles need more than a switch: ffmpeg reads a torrent's file from stdin as it arrives, so a subtitle track made that way is only complete at the end, and `<track>` loads a file once. It needs a design where the track grows (or is fetched again). The hls.js preload from the plan was dropped: the player mounts right after the source is found, so it would save almost nothing.
- **Events.** `playback_speed_changed`, `subtitles_adjusted` (kind: nudge, rate_fix, two_point, reset, look) and `player_feature_used` (picture_in_picture, double_tap_seek, frame_step, shortcuts_panel, captions_key, speed_key). The privacy page now says speed and features are sent, and that subtitle text never is.

## The web player: a failed version tries the next one, and viewers can pick a language (2026-12-20)

The plan is `docs/plans/SOURCE_PICKER_PLAN.md`. It has the evidence (Reddit, PostHog, 12 live films). This is what was built from it, and why. Phase 4 (real audio tracks) and the speed estimate are not built.

- **A dead end is now a retry.** Before, when the server found releases and none played, the page showed "No signal" and a list of "sources". Now the server says `retry: true` in that case (new `Outcome::Failed` in `apps/server/src/play.rs`). The page asks again, up to 2 more times, and starts no new ask after 150 seconds. The count and the clock start over when the search changes (another language, another pick, another release left out). It needs no list of what failed: the server already moves releases that failed in the last 5 minutes to the back (`FailureMemory`), so each ask reaches other releases. The viewer sees "Finding a version that plays" and "That one did not start. Trying another version." Only after that does the failure card show.
- **Rejected: ping every source from the page and pick the fastest.** The server already races a few candidates and checks the start of the file before it hands one out. A second round of probing in the browser would repeat that work, cost more traffic, and a torrent that answers a ping is not one that plays. The retry gets the same result with no new machinery.
- **A version the viewer picked is never replaced by itself.** Same for a party guest, who plays what the host plays. For them the page does not retry. The failure card still offers "Try another version", and a tap on it is the viewer's own choice.
- **A version that shows no picture gives way too.** Before, only a file the browser could not decode did. Now an hls.js fatal error (not a network or media one that it can fix) and 45 seconds without a first frame do the same, through the same path (`onError(message, true)`). The 45 second timer does nothing if the video is paused, so a browser that blocked autoplay and a guest who is held by the host are not counted as failures. The first frame clears an error that was shown (`onStarted`).
- **Language only changes the order.** The page sends `language` (a code like `hi`) and the server sorts, after the heavy-file and 10-bit rules, by `language_rank`: 0 when the title names that language first and at least 5 people share it, 1 when it names none or names it later, 2 when it names only other languages. Nothing is hidden. Hiding was rejected, as `design.md` already rejects a blanket language filter: a title with no language word is very often the original audio, and that can be exactly what the viewer wants. The 5-seeder floor is there because a rare release that says "Hindi" but never starts is worse than a good one that says nothing. With no `language` the order is the same as before.
- **Where the language words come from.** The sources document (`languages[].words`), through `akidev_core::languages::named_in`. There is no second table in the code. The cost: a language with no words in the document does not match anything. Today that is Malayalam, Kannada, Marathi and others. The words must be published in the sources document, outside this repo. Until then those chips do not appear and a saved `ml` does nothing.
- **Dual audio is a tag, not a language.** `Dual Audio` or `Multi Audio` in a title sets `dual_audio`. The row says "Two audio tracks". The server still plays the first audio track in the file, so a title that is Hindi + English can start in English. That is what Phase 4 is for. The page does not promise the audio: the note says "No version says Hindi" and never "this is Hindi".
- **The language is kept in the browser** (`akidev.language`) and sent with each play. The privacy page says so. Choosing a chip clears a picked version, forgets what did not play, and starts again from the same place (if at least 5 seconds in).
- **The picker says "Versions", not "Sources".** "Source" is a word of ours. A row now reads "Hindi · 1080p · 2.4 GB", with a few plain tags (Starts fast, Two audio tracks, Season pack, Large file, Few people sharing). The file name, seeders and indexers moved behind "Details". "Large file" is over 9 GB for a film and over 3 GB for an episode, the same line the server's heavy sort uses. Order is "Best first" (as the server sent it) or "Smallest first". A row is a button, and "Details" is a second button beside it, so no button sits inside another.
- **Rows can look alike.** Two Hindi 1080p files of 2.4 GB read the same until "Details" is opened. Left as is: more text per row would bring back the wall of words this change removes.
- **Events.** `version_switched` (reason: failed, slow, none_played; tries), `versions_opened` (from: player, waiting, error_card), `version_picked` (how: row, try_another; position), `language_preference_set` (code, or `any`), `language_result_shown` (matched, not_found). The failure card also sends the existing `playback_failed` with stage `no_source`. The privacy page lists the version switches and the language code, and says no version name is sent.
- **Not built.** Phase 4 (real audio tracks, so a Hindi viewer gets the Hindi track of a dual file) needs server work and a test with real files. The speed estimate on a row needs a measure we do not have. Both are in the plan.

## The web app can be installed, and opens from a saved copy (2026-12-20)

The plan is `docs/plans/PWA_PLAN.md`. The goal: on a phone, the site installs from the browser (no store review) and feels like an app. This is what was built, and why.

- **A hand-written worker, not Serwist.** The plan said "Serwist after a spike". We wrote `apps/web/worker/sw.js` (about 120 lines) instead. We have no need to save the whole site, only the first screen and a fallback, so a build tool that lists every file buys us nothing. It adds no dependency, and it cannot break `output: "standalone"`. The cost: if we ever want to save every page ahead of time, we write that ourselves.
- **Home opens from the saved copy (the owner's pick, "B").** The worker answers `/` at once with the last copy it saved, and gets a new copy in the background for next time. The data inside is old, so `page.tsx` sends `renderedAt` and `useHome` uses it as `initialDataUpdatedAt`: the data counts as old and is asked for again straight away. The viewer sees the old page for a moment, then the new one. Every other page is network first, waits 3 seconds, then uses a saved copy, then the offline page.
- **What the worker never touches.** Video, API calls, pictures, `Range` requests, anything not a GET, and any other site. It handles only navigations and the built files in `/_next/static/` and `/icon.svg`. `/watch`, `/search`, `/add` and `/add-source` pages are not saved: a film page or a party link would be wrong a day later, and a search should not be kept.
- **One build id.** `next.config.mjs` makes one id per build and stores it in `AKIDEV_BUILD_ID`, because Next reads that file again in each build process and each read would make a different id (we saw the worker, the page and the client scripts get three different ones). The worker file contains it, so each build has a new worker, and each build has its own three caches. The old caches are deleted when the new worker starts. The page also uses it to throw away saved lists from an older build.
- **A kept page must match the worker's build.** Every page has `<meta name="build">`. The worker keeps a copy of a page only if that meta equals its own build, and deletes the kept copy if the fresh one is from another build. Without this, the sequence "worker A, deploy B, open, deploy C, open" served B's page with scripts that no longer exist, and the app showed "Application error" with no way to show the update bar. We hit this in a test. The cost: in that sequence the next open goes to the network once.
- **The update is the viewer's choice.** A new worker waits (no `skipWaiting` on install). The page shows "A new version is ready" with a Reload button, and only that button tells the worker to take over. Reason: a reload in the middle of a film is bad, and the toast is not shown on `/watch`. The page looks for a new worker on open and when the app comes back to the front, because the browser looks only once a day and calling `register` again does not look at all. We saw this in a real browser: register on the same file found nothing, and an explicit `update()` found the new build.
- **The offline page is a real page.** `app/offline/page.tsx` uses the same `StateCard`, `Button` and tokens as the rest, so it looks like the site by construction (the owner asked for this, no white page). At install the worker saves it, and every script, style and font named in its HTML, and the logo. If one of those fails to save, the page still saves and uses a plain font.
- **Saved lists.** react-query keeps the home, catalogue and title lists in IndexedDB for 24 hours (`lib/saved-queries.ts`), written at most once a second. The library saves only when the cache changes, so one save is made right after setup, else a page that never asks again would never be saved. Play links are never saved, because they expire. It is restored after the page loads, not during, so the page and the server agree on the first draw.
- **Not on the phone-app host.** `app.akidev.live` has no manifest, no worker and no install card. That host is for the store apps' deep links.
- **Status bar `black`, not `black-translucent`.** Reddit reports a blur bug on newer iOS with the translucent one. Not verified on a device.
- **Rejected: a server inside the browser.** A page cannot listen on a port or open raw TCP and UDP, and WebTorrent reaches few normal peers. The server stays.
- **Phone details.** Safe-area padding at the edges and under the tab bar, no tap flash, no text selection on buttons, `overscroll-behavior: none` when installed, hover styles only on devices with a pointer, a wake lock while a film plays, and landscape lock in fullscreen. The wake lock and landscape lock are in `lib/screen.ts`.
- **Install card.** One second after the page opens (it was 15 seconds, and the owner found that too slow), on a phone, not installed, not shown in the last 30 days, not in a party, not on `/watch`. Android uses the browser's own prompt. iPhone has none, so the card says to tap Share, then Add to Home Screen.
- **Kill switch.** Build with `SERVICE_WORKER=off`. The served worker then removes itself and all its caches, and the page stops registering a worker (else it would register again, remove itself again, and reload the page in a loop). Tested: a phone that has the worker ends with no worker and no caches once its browser checks for an update.
- **Events.** `web_app_opened` (browser or installed), `install_prompt_action` (shown, accepted, dismissed, installed; via android_prompt or ios_sheet), `app_update_action` (shown, applied). The privacy page lists them and says what the phone keeps.
- **The update bar and the install card share the place above the tab bar, so they never show together.** `service-worker.tsx` sends the window event `akidev-update-waiting`. The install card hides when it gets it (and does not show later in that visit). Toasts now sit above the tab bar on phones, and an action in a toast (Reload) is styled like the main button.
- **Not verified.** The `display-mode: standalone` CSS rule (the card hiding in installed mode was tested with a faked `matchMedia`). A slow update check: on a busy page (`/`, `/anime`) the browser's check for a new worker took 20 to 30 seconds on a local server, probably because it queued behind image requests. On the live site it should be faster, but time it. A real iPhone and a real Android phone (install, status bar, safe areas, the gap at the bottom of an installed iPhone app, lock screen). Cloudflare's behaviour for `/sw.js` on the live site. The look of the update toast's Reload button (the toaster has `unstyled: true`).

## Words in buttons and chips stay on one line (2026-12-20)

Found by crawling every page at 390, 360 and 320 px wide and listing short texts that broke onto two lines. The worst was "Download in the app" on every title page.

- **The rule.** A button, chip or tag never wraps its words: `Button` (`components/button.tsx`) has `whitespace-nowrap`, and so do the Trailer link, the versions panel's chips and tags, the party panel's small buttons and the store badges. Long running text (paragraphs, FAQ questions, titles with `line-clamp-2`) still wraps, because that is what it is for.
- **Title page actions.** The row is now "Download in the app" taking the free space, with "Trailer" beside it. Under 360 px wide each takes a full row, instead of squeezing the words.
- **Store badges** on the phone-app page stack under 360 px, and the "Already installed? Add Akidev sources" link uses 14 px there.
- **Not checked:** the player's own controls and the versions panel with real rows, because the play call does not work from the test browser here. Their classes were read, and the chips and tags were fixed from that.

## A card that offers the desktop app to Windows and Mac visitors (2026-12-20)

The owner asked for this: a person who opens the site on a computer should be pushed to the desktop app. It is better for them (a native player, downloads for offline) and lighter on our server.

- **A card, not a blocker.** It sits at the bottom right, one second after the page opens, with "Not now" and "Download". "Forced" was rejected: a window that blocks the page makes people leave, and one "Not now" is remembered for 30 days (the same key as the phone card). Download starts the installer at once (the owner wants as few clicks as possible): the button links to `/download/windows` or `/download/mac`, a route (`app/download/[platform]/route.ts`) that sends the browser to the newest file on GitHub. If GitHub does not answer or the release has no file, it sends the visitor to `/download` instead. It is a plain link, not a router link, so the router does not try to open a file as a page. Download also counts as an answer, so the card is not shown again.
- **Only where the app runs.** Windows, and Macs with Apple silicon (the app's own requirement). Safari cannot say which chip a Mac has, so it gets the card. Chrome can, and an Intel Mac gets nothing. Linux, phones and iPads get nothing. Not shown on `/watch`, in a watch party, on `/download` itself, while an update bar waits, or in an installed app.
- **Same component as the phone card** (`install-prompt.tsx`): the timing, the dismiss key and the rules are shared, so there is one place to change them. The text is the line the download page already uses.
- **Events.** The same `install_prompt_action` with a new value `desktop_card` for `via`: shown, accepted (Download), dismissed. The privacy page says the offer of the desktop app is counted.
- **Not checked.** The Download link opens the page, not the file, so we cannot tell a download that finished. A Mac with an Intel chip on Safari still gets the card.

## A quiet line when the film is buffering, on a computer (2026-12-20)

The owner wants the desktop app pushed gently, at the moment it helps most.

- **Where.** Under "Buffering" in the player (`components/desktop-hint.tsx`, mounted inside the player's wait message): "Slow? The desktop app plays straight from your computer. Get it for Windows", and a small ×. It is one dim line, not a window, and it goes when the wait ends.
- **When.** Each wait gets its own line, but only after 3 seconds of waiting, so a seek or a quick re-buffer shows nothing. There is no limit per film: a slow connection that waits ten times sees the line ten times. That was the request ("on each buffering"). The × stops it.
- **Who.** The same people as the card: Windows and Apple silicon Macs, not in a watch party, not if they said "Not now" or ×. They share one memory (`akidev.install-dismissed`, 30 days), so a no to one is a no to all.
- **The link starts the installer** (`/download/windows` or `/download/mac`). A download does not leave the page, so the film stays. If GitHub fails, the route sends the tab to `/download` and the viewer leaves the film (it remembers where they stopped).
- **The claim.** "Plays straight from your computer" is true because the desktop app runs its own server on the viewer's machine. It does not promise a faster start: how fast a torrent starts depends on its peers.
- **Events.** `install_prompt_action` with via `desktop_stall` (shown, accepted, dismissed), and the existing `download_clicked` with from `desktop_stall` or `desktop_card`. The privacy page says it is also counted while a film buffers.
- **Tested** with a fake play answer and a stream that never answers: the line shows on Windows, not on Linux; the link started the real GitHub download and the page stayed on the film. Not tested with a real stall.

## Picture restart and a stricter HEVC check (2026-12-20)

The owner saw, on iPhone, a film that said it was playing and moved its clock with nothing on screen until they paused and played again.

- **What we know.** We could not make it happen on the iPhone simulator (resume, new start) or the Android emulator. The PostHog data is too small to show it. So the cause is not proven. Do not read this entry as a root-cause fix.
- **Suspects, not changed.** (1) On a resume the player calls `play()` and then, within half a second, sets `currentTime`, before the first frame is drawn. Seeking before the first frame is a known cause of this symptom on iOS. (2) iPhones from iOS 17.1 use hls.js with `ManagedMediaSource` (hls.js 1.7 reports it as supported), not the native player, so a converted stream has different bugs from a plain file.
- **Safety net: restart the picture.** `player.tsx` already looks at the player once a second. If the clock moved, the player is not paused, seeking or waiting, the page is visible, and `getVideoPlaybackQuality().totalVideoFrames` did not grow for 3 ticks in a row, it does what the viewer does by hand: `pause()` then `play()`. Once per start of a version, and only when the viewer is alone (a pause in a party would stop everyone). It sends `playback_picture_restarted`, so we can count how often it happens and on what.
- **Why frames, not the clock.** The clock and the sound keep going when the picture is stuck, so only a count of decoded frames tells the two apart. A still scene still decodes frames, so it is not mistaken for a stuck one.
- **HEVC.** The site tells the server it can play HEVC if `MediaSource` says it plays Main (8-bit). The server then copies 10-bit HEVC too. A phone that decodes only 8-bit would play the sound and show nothing, and a pause and play would not help. The check now needs Main and Main 10. A phone that fails it gets a H.264 version made for it. The level is still tested at 4.0 only, so a 4K file on a phone that tops out lower is not caught.
- **Tested.** In headless Chrome with a real mp4: normal playback for 13 s gave no restart. With the frame count frozen, one pause and play at about 4 s, and no second one. Not tested: a real stuck picture on a real phone.

## Calmer failure message, one install card look, and why "not supported" lied (2026-12-20)

- **"Your browser cannot play this file" was often wrong.** Safari gives the same error (code 4, "not supported") for a format it cannot decode and for a file the server refused or did not have. The old code skipped the check for that code, so a daily limit (429), an expired stream (404) or a server error all showed up as "a codec it does not support". Now `explainFailure` in `lib/play.ts` asks the server first (a HEAD sends no video): 429 gives the daily-limit text and never switches version (the next one is refused too), a 2xx gives "This version is in a format your device cannot play", anything else gives "This version could not be loaded". Both of the last two still let the page try the next version by itself.
- **Where the message lives.** It used to be a floating box fixed over the page, so it sat on top of the Versions panel. It is now drawn by the player in the middle of the picture (`failure` prop): one dim line and one button, no box, and the spinner is hidden while it shows. Panels cover it because they come later in the player. The language note ("No version says ...") is a small pill under the top bar (`note` prop). No retry button for the daily limit.
- **One look for the three offers.** The Android install, the iPhone steps and the desktop app card share `Offer` in `install-prompt.tsx`: app icon, a title, one line, one button, and a small × (the old "Not now" text button is gone). The title is short so it never cuts.
- **No one-tap install on iPhone.** Researched: Safari has no `beforeinstallprompt` and no way for a page to open Add to Home Screen. A WebKit bug asking for one is still open, and an Apple engineer said they do not want sites starting that UI. `navigator.share()` opens the share sheet, but in the simulator that sheet had no Add to Home Screen row, so we do not use it. iPhone shows two taps (Share, then Add to Home Screen). Android Chrome and desktop Chrome can install in one tap, and do. On iOS 26 every site added to the Home Screen opens as a web app by default.
- **Not checked.** A real iPhone share sheet (it may show Add to Home Screen where the simulator does not). Which of the earlier "codec" errors were really limit or server errors: we cannot tell, because they were not logged apart.

## The installed iPhone app draws under the status bar (2026-12-20)

The owner saw a black band at the top of the installed app, where the clock and battery are, and wanted the page to use it.

- **How.** `statusBarStyle` is now `black-translucent` (it was `black`, which parks the page below the bar). The page then starts at the very top of the screen, so anything pinned to the top has to move down by the safe area. `globals.css` has `--top: env(safe-area-inset-top)`. It is 0 in a browser tab and on Android, so nothing changes there.
- **Who moves.** The top bar is taller by `--top` and pads its content down (its shade and blur cover the status bar too). `main` has `padding-top: --top`, so every page keeps its old spacing. Full-width pictures at the top of a page (the home hero, a title's banner, and their loading shapes) use `.under-status`: a negative margin of the same size, so the picture goes under the status bar. The player's top bar and its notes, the side panel header and the "Join them" bar are moved down the same way.
- **Tested.** In headless Chrome with a 59 px top inset: the hero starts at y 0, the bar content sits below the inset, and a plain page (Privacy) clears the bar. Not tested: a real iPhone in the installed app (the headless inset is a stand-in), landscape, an iPad.
- **Text colour.** `black-translucent` always draws white clock and battery, which suits this dark site.
- **The real cause of "it still did nothing".** Next streams the page title, the manifest link and all the `apple-mobile-web-app-*` tags into the body for normal browsers. iPhone Safari reads only the head when someone adds the site to the Home Screen, so it saw none of them: no short name, no manifest and no translucent bar. The Add sheet even offered the long page title instead of "Akidev". `htmlLimitedBots: /.*/` in `next.config.mjs` makes Next put them in the head for every browser. The tags are small, so the cost is a few hundred bytes of head.
- **Tested in the iPhone 17 Pro simulator (iOS 26.4).** Before the fix a fresh install had a 812 px tall page (874 px screen) and the hero started below the bar. After it, a fresh install has an 874 px page, `--top` is 62 px, the top bar is 118 px tall from y 0, and the hero picture goes under the status bar. The style is fixed when the app is added, so people who already added the app must remove the icon and add it again. A page that came from the service worker cache can still be the old one, so test on a new address.

## Memory caps on the site and the API (2026-12-24)

The site went down (Cloudflare 522). The server ran out of all 4 GB of RAM and 2 GB of swap. While it was out, the network service timed out setting an IPv6 address and marked the network card as failed (logged once in 33 days, at 22:57 UTC on 2026-12-23). The server dropped off the network about 40 to 55 minutes later, most likely because the address lease ran out and was not renewed. It kept running, but nobody could reach it.

- **Chosen:** limits in `docker-compose.yml`: the API gets 2 GB of memory plus 1 GB of swap, the site 1 GB and no swap. That leaves about 1 GB for the system. A container that goes over is killed and restarted by itself, and the server stays up.
- **Rejected:** a bigger server (costs more, and a leak would fill it too). A nightly restart (memory filled up several times a day).
- **Trade-off:** a kill cuts the streams or page loads of that moment. This does not fix why memory grows. The site went from about 150 MB to 2 GB, so it looks like a leak. That is not looked into yet.

## Direct links for episodes with no torrent (2026-12-28)

Some Indian shows have almost no torrents. Bigg Boss season 20 had 5 of 106 episodes. The HdHub Stremio addon lists direct download links for most of the rest.

- **Chosen:** a `links` list in the sources document, asked only when no torrent could play. The desktop and TV apps hand the link to their player. The website's server reads the link and converts it like a torrent.
- **Rejected:** TorBox "web download". None of 23 sampled links was cached there, and one 1.2 GB file was only 68% done after 318 seconds. Rejected too: private trackers (accounts, and a passkey inside the magnet), and making links into releases (they would reach the torrent engine, the debrid check and the release list old apps read).
- **Rules for a link:** HTTPS, a listed host, the season and episode in the file name. The server follows no redirect.
- **Running time:** a link is only refused when it is too short. The catalogue says Bigg Boss runs 42 minutes and the real episodes run 67 to 68.
- **Trade-off:** the files are pirated copies on someone's addon. It can vanish, and it adds takedown risk. PixelDrain gives one IP 6 GB a day, then slows to 1 MiB/s, and the whole website shares the server's IP.
- **Not done:** saving a link for offline, and picking a link from the versions list.

## A second anime catalogue when AniList refuses (2026-12-29)

AniList answered the server's address with 403, and every anime page failed. It was the only provider in the anime chain. It looks like a block of the address: a rate limit is a 429, and the same request worked from other addresses. The likely reason is the number of requests. Visits to `/watch/anime-...` that look like a crawler's rose from 28 on 19 December to 543 on 26 December, and every new title is a request.

- **Chosen:** `backups` in the sources document: providers asked only when a kind's whole chain failed. Kitsu, through the Anime Kitsu addon that the id mapper already used, backs up anime.
- **Ids:** Kitsu has ids of its own, so its rows carry marked ids (`anime-animekitsu~kitsu_3a7442`), as a plugin's do. A title opened by an AniList id is found through that id and keeps it, so links and history stay the same.
- **Why not in `chains`:** released apps read the same document. They would take a Kitsu id for an AniList one and open another title. They ignore a field they do not know.
- **Fewer requests:** after a 403 or 429 AniList is left alone for 10 minutes (`pause_secs`), a title is kept for an hour and a row for 30 minutes. Kept answers no longer depend on the version of the document: each publish raises it, so every kept answer was lost at once (version 59 was published on the evening of 28 December).
- **Rejected:** asking AniList over IPv6. It goes round the block, and the same requests could get that address blocked too.
- **Trade-off:** Kitsu's titles are mostly the Japanese names, and it gives no cast, studios or related titles. A genre is picked from the first 80 titles. An answer read before this change is asked for once more.
- **Not done:** keeping crawlers off `/watch`, and asking AniList to lift the block.

## The screen stays on while a video plays in the desktop app (2026-12-30)

**The problem.** The app only asked the computer to stay awake while it was saving a download, never while a film played. mpv does not ask either, because the app draws the picture itself. So with nobody touching the Mac, the screen saver came on in the middle of a film. On a Mac where a company sets the rules, that can be after 15 minutes, and it locks straight away.

- **Chosen:** while a video plays, the app asks the system to keep the screen on. This also holds back the screen saver and its lock. Finding a source and buffering count as playing. A pause, the end of the film and a failure do not.
- **Chosen:** the screen stays on for one more minute after playing stops (`SCREEN_ON_AFTER` in `apps/desktop/src/app.rs`). Basically, between two episodes, or when someone else in a watch party pauses, nobody has touched the computer for a long time, so the screen could go dark at once. A party waits at most 45 seconds for its guests, so a minute covers it. The trade-off: after you pause, the screen stays on up to a minute longer than it has to.
- **Chosen:** one lock for both reasons (playing and saving), held by the app window. On Windows there is only one such setting per thread, so a second lock would undo the first when it ends.
- **Rejected:** a lock inside the watch page (the Windows problem above), and keeping the screen on for the whole watch page (a paused film would keep it on all night).
- **Not covered:** closing the lid, or choosing Sleep or Lock yourself. The computer still sleeps then, as it should.
