# Deep links and any-address sources for the manga app

Status: plan, nothing built. Researched 2026-11-29. Applies to `apps/manga-ios`, `apps/manga-android`,
`apps/web`, and the engine in `crates/manga` and `crates/manga-ffi`.

## 1. What is asked

1. A website owner puts one link on their page. A reader taps it. The installed Akidev app opens with the
   "add repository" sheet already filled in.
2. A repository address does not have to be a GitHub link. Any address that returns the format we accept
   must work.

## 2. What exists today (read from the code)

More than expected is already built. This plan fills the gaps.

| Piece | State | Where |
|---|---|---|
| `akimanga://add-repo?url=` on Android | Works | `AndroidManifest.xml` (intent filter), `MainActivity.opened`, `AppModel.propose` |
| `akimanga://add-repo?url=` on iOS | Works | `Info.plist` URL type, `AkiMangaApp` `.onOpenURL`, `AppModel.propose(repository:)` |
| The "add repository" bottom sheet | Works on both | `RepoAddSheet.kt`, `RepoAddSheet.swift`. It shows name, signed or not, the source list, then "Add". Nothing is kept before the tap |
| GitHub address to raw folder | Works | `repo::base_of` in `crates/manga/src/repo.rs` |
| Any `https` folder with `index.json` | Works | same function, `_` branch |
| Web link that opens the app (https) | **Missing** | no `applinks` entitlement, no `autoVerify`, no landing page, no `.well-known` files |
| Address that is not a folder | **Missing** | the engine always appends `index.json` |

So the first request is mostly "make it work from a normal web link". The second needs an engine change.

## 3. Research

### 3.1 Why a custom scheme alone is not enough

`akimanga://` works from a link on a page in Safari and in Chrome. It fails in four common cases:

- The app is not installed. The tap does nothing, with no message.
- The link sits in Discord, Reddit, GitHub Markdown, many in-app browsers and most chat apps. These only
  make `http` and `https` addresses clickable, or they block unknown schemes.
- Any app can claim the same scheme on Android.
- iOS shows an "Open in Akidev?" prompt each time (acceptable).

So the public link must be `https`. The custom scheme stays as the fallback that the landing page uses.

### 3.2 iOS: Universal Links

Facts from Apple's documentation ([Supporting associated domains](https://developer.apple.com/documentation/xcode/supporting-associated-domains.md)):

- Host a file `apple-app-site-association` at `https://<domain>/.well-known/apple-app-site-association`.
  No redirect. No `.json` extension. Under 128 KB. No signing needed.
- Add the entitlement `com.apple.developer.associated-domains` with `applinks:<domain>` to the app.
- Since iOS 14 the phone does not fetch the file from our server. It fetches it from an Apple CDN.
  The CDN can take up to 24 hours to see a change, and phones re-check about weekly.
  Plan for a delay after the first deploy.
- A Universal Link does not open the app when the person types it or pastes it in the Safari address bar,
  or when the tap starts on the same domain. This is why the landing page also needs an "Open in app" button.
- SwiftUI receives it in `.onOpenURL`, the same place the custom scheme goes today.

### 3.3 Android: App Links

Facts from Google's documentation ([configure assetlinks](https://developer.android.com/training/app-links/configure-assetlinks), [troubleshoot](https://developer.android.com/training/app-links/troubleshoot)):

- Add an intent filter with `android:autoVerify="true"`, scheme `https`, the host, and a `pathPrefix`.
- Host `https://<domain>/.well-known/assetlinks.json` with content type `application/json`.
- The file lists the package `live.akidev.manga` and the SHA-256 fingerprint of the **signing** key.
  With Play App Signing, use the fingerprint from Play Console (Setup, App signing), not the local one.
  The file may list several fingerprints, so debug and release both work.
- Android checks the file at install and again from time to time.

### 3.4 What other manga apps do

- Mihon (and forks) accept `mihon://add-repo?url=...` and `tachiyomi://add-repo?url=...`. Repository owners put a
  web page with an "Add to Mihon" button in front of it. This is documented by third-party guides, not by
  Mihon's own source, so check the manifest before copying it. A well-known example is the
  [Keiyoushi add-repo page](https://keiyoushi.github.io/add-repo).
- Aidoku 0.7 and later has an "Add Repository" button on the community site. I could not confirm its exact
  scheme. Not needed for us.

Lesson: the winning shape is one **hosted landing page** that every repository owner links to, plus a custom
scheme behind it. We copy that shape and keep our own scheme name.

## 4. Design

### 4.1 The public link

```
https://app.akidev.live/add?url=<address, percent-encoded>
```

`app.akidev.live` is the phone app's host (`APP_HOST` in `apps/web/src/constants/site.ts`). One link format
for everyone. A repository owner needs no account and no change on our side.

The page does this:

1. It shows the name "Add this repository to Akidev" and the host of the address, in text.
2. The installed app (Universal Link or App Link) opens before the page is even seen, when the system allows it.
3. If the page does show, it has a primary button "Open in Akidev" (`akimanga://add-repo?url=...`).
4. Below it: "Get the app" with the App Store and Google Play buttons (`APP_STORE_URL`, `PLAY_STORE_URL`).
5. Below that: the raw address with a "Copy" button, so the person can paste it in the app by hand.
   The app already has paste on the welcome screen and in the add sheet.

The page never fetches the address itself. It never adds anything. It only hands the address to the app.

### 4.2 Wiring in the apps

iOS (`apps/manga-ios`):

- `project.yml` and `App/AkiManga.entitlements`: add `com.apple.developer.associated-domains`
  with `applinks:app.akidev.live`.
- `AkiMangaApp.onOpenURL`: today it sends every non-file URL to `propose(repository:)`. That function takes
  a bare address or an `akimanga://` link. Add one more case: an `https` URL whose host is `app.akidev.live`
  and whose path is `/add`. Take the `url` query value out of it. Share this parsing with the `akimanga` case.

Android (`apps/manga-android`):

- `AndroidManifest.xml`: add a second `VIEW` intent filter with `autoVerify="true"`, `https`,
  host `app.akidev.live`, `pathPrefix="/add"`.
- `AppModel.propose`: handle the `https` form like the `akimanga` form. Same query parameter.
- The activity is `singleTask` and already handles `onNewIntent`, so a link tapped while the app runs works.

Web (`apps/web`):

- New page `src/app/add/page.tsx`, shown on the app host.
- `src/middleware.ts`: the app host currently sends every path except `/` and `/app` to the main site.
  Add `/add` to the allowed paths.
- Two route handlers for the `.well-known` files, so they return `application/json` with no redirect.
  The middleware matcher already skips paths that contain a dot, so it does not touch them.
- Add `robots` `noindex` on `/add`. It is a tool page, not content.

Both apps keep the same behaviour after the link arrives: `PendingRepo` opens `RepoAddSheet`, which fetches
and shows the preview. The person must tap "Add". A link never adds a repository on its own.

### 4.3 The "install bottom sheet"

`RepoAddSheet` is already that sheet. It adds the repository, and the Sources tab then lists the sources to install.
The user asked for the source to be added and the install sheet to appear. Two options:

- **A (recommended, small):** Keep the sheet as is. After "Add", go to the Sources tab (already done:
  `model.tab = .sources`).
- **B (small extra):** Support an optional `&source=<id>` parameter. After "Add", the app opens the install
  sheet for that one source. Useful for a site that wants "Install ThisSite" and not "Add whole repository".
  The sheet needs a new line of copy and one more state. `install_from_repo(base, source)` already exists.

Recommendation: ship A first, add B in the same change only if the owner wants it (open question 2).

### 4.4 Accept any address that returns the format

Today `base_of` turns every address into a folder ending in `/`, and `fetch_index` appends `index.json`.
That fails for `https://example.com/api/aki-repo`, `https://example.com/repo.json`, a link with a query string,
or a Gist.

What "the format we accept" means: an `index.json` document (`Index` in `repo.rs`) whose files have a relative
`path` and a `sha256`.

New rule, in this order. The first step that returns a valid index wins.

1. GitHub address: same as today (raw folder, `index.json`). Keep this.
2. The link as given, if its path ends in `.json` or it has a query string.
3. The link as given, for any other link (a dynamic endpoint with no extension).
4. The link plus `index.json` (today's folder behaviour).

Do not guess blindly: step 2 and 3 are one request each. A body is "valid" only if it parses as an `Index` and
passes `validate()`. Cap the size as today (`MAX_INDEX` is 1 MB).

What must change so the rest still works:

- **Identity.** The store keys a repository by its `base` folder. Add the exact index address as the stored
  value (a new column, with a migration that fills it as `base + "index.json"` for old rows). All later
  calls (`repo_sources`, `install_from_repo`, `update_sources`) fetch the stored index address, not
  `base + index.json`.
- **File paths.** Files in the index are relative paths, resolved against the index address's directory.
  For an endpoint like `/api/repo?id=3` that directory is `/api/`, which may be wrong. Allow a path in the
  index to be a full `https` address. This is safe because every file is checked against its `sha256`
  before use. Update `inside()` to accept `https://` addresses, and keep refusing `..`, backslashes and
  other schemes.
- **Signature.** Today the signature is the file `index.json.sig` next to the index. For a plain `.json` file,
  look for `<same address>.sig`. For a dynamic endpoint, allow an optional index field `sig_url`. It only
  says where to read the signature. The key is still the one named in the index (and still pinned
  the first time, as today).
- **Redirects.** The shared HTTP client already refuses a redirect to a private address and caps redirects.
  Keep it. Record the address the person typed, not the final one, so the identity stays stable.
- **Content type.** Do not require `application/json`. Many hosts serve JSON as `text/plain`
  (raw GitHub, Gist). Parse the body.
- **Errors.** Replace "there is no index.json at {base}" with a message that names what was tried:
  "This address did not return a repository list." Keep the existing messages for a bad hash or
  a bad signature.

Tests (extend `crates/manga/tests/repo.rs`, which already runs a local server):
`.json` address, extensionless address, query-string address, address that redirects, plain `text/plain`
type, index with absolute file paths, old stored repository still updating after the migration.

### 4.5 Safety

A repository decides which sites the app contacts. A web link must not be a way to slip one in.

- The link only **proposes**. The sheet shows the name, the host in plain text, signed or not, and the
  source list, as now. Nothing is stored until "Add".
- Show the address host on the sheet. Today it shows the repository name only, which the owner chooses.
  A name like "Akidev Official" on a strange host must not look trusted.
- Accept only `https` (and `http` to this machine for tests), as `https_or_local` does.
- Never fetch from the landing page. No analytics on the address (it may carry private tokens).
- Ignore a second link while a sheet is open from a first one, or replace it. Decide in the build step.
- Block links on iOS that arrive while the app shows the lock/onboarding screen? Check how onboarding
  works first: the link should wait until the main screen is up, then open the sheet.

## 5. Order of work

Each step ends with a check that passes before the next.

1. **Engine: any address.** `base_of` becomes an `index_of`-style resolver, store column and migration, `inside()`
   change, signature location. Check: the new tests in `crates/manga/tests/repo.rs`, all old tests still pass.
2. **FFI.** `preview_repo`, `add_repo`, `repo_sources`, `install_from_repo` use the stored index address.
   `RepoInfo` keeps `base` for the screens (so the apps need no change). Check: `cargo test -p akidev-manga-ffi`.
3. **Web.** `/add` page, middleware path, the two `.well-known` handlers. Check: open the page in the browser
   pane with a sample address; `curl -i` both files (200, `application/json`, no redirect).
4. **Android.** Intent filter, `propose`. Check: `adb shell am start -a android.intent.action.VIEW -d
   "https://app.akidev.live/add?url=..."` opens the sheet; `adb shell pm get-app-links live.akidev.manga`
   shows the host as verified (needs the web step deployed and the right fingerprint).
5. **iOS.** Entitlement, `onOpenURL` case. Check in the simulator:
   `xcrun simctl openurl booted "https://app.akidev.live/add?url=..."`. Note: the simulator needs the
   AASA file live on the host; until then test with the `akimanga://` form.
6. **Real phones.** Tap the link from Notes, Messages and a web page on both. Test with the app not installed.
7. **Docs.** Update `docs/design.md`, `docs/flow.md`, `apps/manga-ios/USER_FLOW.md`; add the owner guide
   (section 6).

## 6. A short guide for repository owners (to publish on the site)

- Host your `index.json` anywhere on `https`. A file, a folder, or an endpoint that returns the JSON.
- Put this link on your page:
  `https://app.akidev.live/add?url=https%3A%2F%2Fexample.com%2Findex.json`
- Optional: sign the index (`index.json.sig`) so readers see "signed".
- Optional: a button image and the two store links.

## 7. Risks

- AASA delay: iOS may not open the app for up to a day after the first deploy, and only after install or update.
  The landing page's "Open in Akidev" button covers this.
- Wrong Android fingerprint: the link opens in the browser, not the app. Use the Play Console fingerprint and
  list the debug one too.
- The `.well-known` files must not be redirected by the CDN or the `www`/host rules. Test with `curl -I`.
- Absolute file paths in an index add a new thing a repository can point at. The hash check limits the harm,
  and the sheet's host display limits the surprise.
- Old app versions ignore `https` links (they open the browser, then the store page). Harmless.

## 8. Open questions for the owner

1. Is `app.akidev.live` the right public host for the link, or should it be `akidev.live/add`?
   (The plan uses the app host.)
2. Do you want the single-source link (`&source=<id>`, option B in 4.3) now or later?
3. May a repository index name file paths as full `https` addresses (needed for endpoints), or should the
   engine only accept relative paths and a folder-like address?
4. If a source JSON (not a repository) is also linkable: do you want `add-source?url=` for the existing
   "add a source by hand" sheet (`SourceAddSheet`)? Not planned yet.
5. Apple Team ID and the Play App Signing fingerprint are needed for the two `.well-known` files. I do not
   have them in the repo.
