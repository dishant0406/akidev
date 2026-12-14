# PostHog in the iOS and Android manga apps

Status: research and plan only. Nothing is built. Written 2026-12-14.

## The idea in one paragraph

Add PostHog to the iOS and Android manga apps. It tells us how people use the apps, and it lets us
show a short survey inside the app, with no app update. The apps have no analytics today. The
desktop app and the site already use PostHog (project 669489), so the rules for what we send are
already written. We follow the same rules.

## What the research found

### Surveys: yes, on both, and the UI is built in

- **iOS.** The `posthog-ios` package draws the survey with SwiftUI. You set `config.surveys = true`
  and nothing else. It needs iOS 15 or later (we ship iOS 26). Version 4 is Swift Package Manager
  only and needs Xcode 26 or later. This Mac has Xcode 27.2.
- **Android.** The survey UI is a separate, optional module: `com.posthog:posthog-android-surveys-compose`
  (1.2.0). The core SDK finds it by itself when you set `surveys = true`. It draws a Material 3 bottom
  sheet in its own window above the current screen. PostHog marks Android surveys as beta.
- **Our own look later.** Both SDKs let us replace the UI with our own `surveysDelegate`. We do not
  need this on day one. It is the way out if the built-in sheet clashes with the Aki design.
- **Gaps.** On Android, a custom survey position is not supported, and HTML in a question
  description shows as plain text. I did not check every question type. The full table is at
  https://posthog.com/docs/surveys/sdk-feature-support.md

### Build size: the main risk, and we can control it

- **Android.** Published file sizes on Maven Central: core SDK 443 KB, surveys module 283 KB. These
  are before R8 shrinking, so the real cost in our APK is smaller. The surveys module pulls in
  Material 3, `material-icons-core` and `ui-tooling-preview`. Our app has no Material 3 today, so
  this is the biggest unknown. R8 should remove what is not used. Measure it, do not guess.
- **iOS.** PostHog publishes no size number. The package has three switches (SwiftPM traits):
  `SessionReplay` (brings libwebp), `CrashReporting` (brings PLCrashReporter) and `Surveys`.
  All three are on by default. We turn off the first two and keep `Surveys`. We do not use replay,
  and desktop already reports errors another way.
- **Today:** the Android release APK is 18.8 MB and the AAB is 20.0 MB. I did not measure iOS.
- **Suggested limit:** the SDK adds at most 1 MB to the Android APK and at most 1.5 MB to the iOS
  download. This is my number, not PostHog's. Step 1 below checks it before we build more.

### Offline: the SDKs already do it

You do not need to write a queue.

- Both SDKs keep events in a file on the phone and send them when the phone is online again.
- **iOS defaults:** send after 20 events or every 30 seconds, at most 50 events in one request, keep
  at most 1000 events. When the queue is full, the oldest events go first. After a failed send it
  waits, doubles the wait each time, adds a random bit, and obeys a `Retry-After` header. I read this
  in the SDK source, `PostHogQueue.swift`. It also watches the network state.
- **Android:** the SDK keeps a file queue, drops the oldest event when full, and sends the saved
  events when the app starts and the phone is online. A `flush()` call while offline sends nothing.
  I did not find the Android default numbers in the docs. Read them from the SDK source in step 2.
- **What can still be lost:** events in a full queue, and events on a phone where the app is
  removed before it ever gets online.

### Tools and packages

- **iOS package:** `https://github.com/PostHog/posthog-ios`, `from: "4.0.0"`, Swift Package Manager.
  Our app uses XcodeGen and a local package, `apps/manga-ios/Packages/AkiManga`. Put the dependency
  and its traits in that package, or in `project.yml`. Check that XcodeGen passes traits through.
- **Android:** `com.posthog:posthog-android` (latest 4.3.4) and the surveys module (1.2.0).
  Add both to `gradle/libs.versions.toml`.
- **`posthog-cli`** 0.18.10 is already installed on this Mac and logged in. Three commands matter:
  - `posthog-cli dsym upload` sends iOS debug symbols, so crash reports are readable.
  - `posthog-cli proguard upload` sends the Android R8 mapping file. We shrink with R8, so without
    this a stack trace shows scrambled names.
  - `posthog-cli api ...` and `posthog-cli exp query` read the data back. We use them to test.
- **The setup wizard** (`npx @posthog/wizard`) edits project files by itself. We skip it. The
  project layout is not standard, and we want to see every change.

## Decisions

1. **Use the two native SDKs, not the Rust core.** The desktop app sends events from Rust
   (`apps/desktop/src/analytics.rs`). We could do the same in `crates/manga-ffi` and write the code
   once. But surveys need the native SDK anyway, so we would run two systems. One SDK per platform
   is simpler.
2. **One thin wrapper per app.** `track(name, properties)` and `setEnabled(bool)`, in one file each.
   With no token, it does nothing, as in the desktop app. All screens call the wrapper, never the
   SDK. This keeps the SDK easy to swap.
3. **Turn off what we do not need.** No session replay, no automatic taps, no automatic screen
   events, no person profiles. We send a short list of events we choose. See below.
4. **No search words, titles typed by the user, comments or file paths in any event.** This is the
   rule from the privacy page: counts, kinds and timings only.
5. **The project token is not a secret.** It only lets events in. Put it in the release build, as
   the desktop workflow does. A debug build has no token and sends nothing.

## Events to send (first version)

Same spirit as the desktop list. Each event also carries the app version and platform, which the
SDK adds itself.

- `app_opened`, with `first_run` yes or no.
- `screen_opened`, with the screen name (home, search, series, reader, library, settings, picks).
- `source_added`, with how (link, QR, list) and how many sources are now installed.
- `search_done`, with the number of results and how long it took. Never the words.
- `series_opened` and `chapter_started` / `chapter_finished`, with the source id and the time to
  load. Not the title.
- `download_started` and `download_finished`.
- `picks_opened` and `pick_opened`, with the list name and the position. This tells us if the
  "People are talking about" screen is useful.
- `share_used`, `read_aloud_used`.
- Errors: failures from the engine, with the message and where. PostHog error tracking, as on
  desktop.

## Plan

0. **Decide** the three open questions below.
1. **Size spike (go or no-go).** On a scratch branch, add the SDK only: iOS with the two traits
   off, Android with core and surveys. Build a release APK, and an iOS archive. Compare with
   today's 18.8 MB APK. If the limit above is broken, stop and rethink before any other work.
2. **Wrapper and start-up.** `Analytics.swift` and `Analytics.kt`, the token from the build, start
   after the first screen so launch is not slower, an opt-out switch in Settings that calls the
   SDK's `optOut`. Read the Android queue defaults. Set `flushAt` and the interval on purpose.
3. **Events.** Add the list above, a few at a time, in the screens that own them.
4. **Surveys with our own UI.** See "Round 2" below. Turn on `surveys`, give each SDK our own
   `surveysDelegate`, and draw the survey in our sheet. Make one test survey in PostHog, target it to
   a test person, and check it on both apps, in light and dark, and with the largest text size.
5. **Symbols.** Add `posthog-cli dsym upload` and `proguard upload` to the release scripts.
6. **Privacy.** Update the privacy page (it says "the site and the desktop app" today), the App
   Store privacy answers, and the Google Play data safety form.
7. **Test.** Airplane mode on a phone: do 5 actions, force-close the app, go online, and read the
   events back with `posthog-cli exp query`. Also test a full queue and a bad token.
8. **Docs.** Write `docs/design.md` and `docs/flow.md` entries, and offer the quiz.

## Open questions

- **Same PostHog project or a new one?** The same project (669489) puts desktop, site and mobile in
  one place. The `$lib` property tells them apart. A new project keeps mobile surveys and funnels
  clean. I suggest the same project, with an `app` property on every event.
- **On by default, or a choice?** Desktop sends by default and cannot turn it off. For the stores, I
  suggest on by default with a clear switch in Settings. Opt-in at first start gives far fewer
  events. This is your call.
- **Built-in survey look or our own?** I suggest the built-in one first, and our own delegate only
  if it looks wrong next to the Aki design.

## Not checked

- The Android queue default numbers.
- Whether the built-in survey sheet looks right with our glass design.
- Whether Play and App Store review need more than the privacy form for this SDK.
- A survey really reaching our delegate on a device. The spike proved it compiles, not that it is called.
- The iOS size as the App Store counts it. The spike used an unsigned, unthinned file.

## Round 2: our own survey UI, the Settings switch and "What's New"

Added 2026-12-14. These three parts share one idea: PostHog holds the content and the rules for
who sees what. The apps hold the look.

### Our own survey UI

Both SDKs let us hand survey drawing to our code through a `surveysDelegate`. The SDK still decides
when a survey is due and sends the answers. We only draw it.

- **iOS.** Set `config.surveysConfig.surveysDelegate` to our own class. Its `renderSurvey` gets the
  survey and three callbacks: shown, response, closed. We show it in `akiSheet`
  (`App/UI/AkiDialog.swift`). The `Surveys` package trait must stay on, because the delegate
  type lives inside it.
- **Android.** Set `config.surveysConfig.surveysDelegate` to our own class and draw in `AkiSheet`
  (`design/.../AkiSheet.kt`). **We then skip the `posthog-android-surveys-compose` module.** The
  spike measured this: the module adds about 95 KB to the download, not the 283 KB of its published
  file, because R8 removes most of it. So the saving is small. We choose our own UI for the look,
  not for the size.
- **Question types.** The SDK has five: open text, link, rating (number or emoji), single or
  multiple choice. We draw the four we will use: rating, choice, open text and link. We make the
  fifth only if we need it. The wire rule: our UI must call the response callback for every answer,
  or PostHog records nothing.
- **Look.** Same sheet, `AkiCard`, `AkiButton` and fonts as the rest of the app, so a survey does not
  look like a visitor.
- **Cost.** More code than the built-in sheet, about one screen per platform. We accept it, because
  the look matters and the size drops.

### The Settings switch

Analytics is **on by default** and a switch turns it off. This is my reading of "a switch to turn
off analytics by default". If you meant off until the person says yes, say so. That is a one-line
change, but expect far fewer events.

- **Where.** Settings, next to the other switches (`AkiSwitch` on both apps).
- **What it does.** Off calls the SDK's `optOut()`. The SDK then sends and keeps nothing, and a
  restart keeps the choice. On calls `optIn()`. Events queued before the switch are dropped.
- **Copy.** Strings live in `content/manga/copy/settings.json`, like the other copy, and the build
  makes `Copy.swift` and `AkiCopy.kt`.

Suggested words (plain, no hedging, and each claim matches the event list above):

- **Label:** Share usage and crash reports
- **Hint under the label:** Anonymous. Helps us fix crashes and improve Akidev.
- **The longer note, below the switch or on a "Learn more" row:**
  "We use these reports to fix crashes, find slow screens and see which features people use, so we
  know what to improve next. They carry no name, no email and no account. They never include what
  you search for, what you read or what you download. Turn this off at any time and Akidev works
  exactly the same. It still checks for news about new versions, using only its anonymous install
  id."

The privacy page and the store forms must say the same thing. Do not ship the note until the event
list has been checked against it.

### "What's New" with PostHog

**PostHog has no ready-made feature for this on mobile.** The nearest one, Product Tours, was
web-only, and PostHog announced it would stop working on 26 September 2026. I could not confirm
the page state after that date. Do not build on it.

What PostHog does give us is a **remote config feature flag**. A flag carries a JSON payload that
the app reads with `getFeatureFlagResult`. You edit the payload in PostHog and the apps get it,
with no release. PostHog's own docs describe it as the way to pass settings to an app without a
deploy. The payload is public: anyone can read it. Release notes are fine for that. Secrets are not.

**How you publish and manage it:**

- In the PostHog web app: Feature flags, new flag, type Remote config, paste the JSON, save.
  To turn it off, disable the flag.
- From the terminal: `posthog-cli api` lists `create-feature-flag`, `update-feature-flag`,
  `feature-flag-enable`, `feature-flag-disable` and `scheduled-changes-create`. So you can also
  publish, change and switch off from the command line, and schedule a flag to turn on at a set
  time. I confirmed the commands exist. I did not run them.
- Use one flag for each platform, `whats-new-ios` and `whats-new-android`. The two apps can ship
  different versions on different days.

**The payload (one JSON object):**

```json
{
  "version": "1.12",
  "new":     { "title": "What's new in 1.12", "items": [ { "title": "…", "body": "…" } ] },
  "missing": { "title": "You are missing out", "items": [ { "title": "…", "body": "…" } ] }
}
```

`version` is the latest version on the store. `new` is shown to people who are on it. `missing` is
shown to people who are not. You can leave one out. You can write the `title` and `items` for each.

**The rules, done in the app (a small pure function, easy to test):**

1. Read the flag. No flag, no payload or no `version`: show nothing.
2. Compare the app version with `version`, part by part (1.9 is below 1.12).
3. **Equal: "new".** Show it if the app has not shown this version yet. Remember the version
   number. So a person sees it once for each release, and never again for that release.
   I read "once in their lifetime" as once for each version. Otherwise the next release could
   never be announced.
4. **Lower: "missing".** Show it if it has not been shown today (the phone's local date). Remember
   the date. The button opens the store page.
5. **Higher** (a beta build): show nothing.

**Edge cases and how we handle them:**

- **A new install** already on the latest version: mark this version as seen at first start. A new
  person should not get "what's new" on top of the welcome screens.
- **No internet on first open:** nothing shows, and it shows on a later open. The flag is read
  again at each start, and the SDK keeps the last answer on disk. I did not verify that the cached
  flag survives a restart offline. Test it in step 7.
- **One sheet at a time.** What's New waits for the welcome screens and the reader to close, and a
  survey waits for What's New. Never show a sheet over the reader.
- **Closed by a swipe or the close button:** counts as seen. No nagging inside the same day or
  version.
- **Analytics switched off. Flags must keep working.** This is a rule: the switch turns off
  reports, and it never turns off flags. I read both SDKs' source to check:
  - **iOS** (`PostHogSDK.swift`): opt-out stops events and the integrations (screen views,
    lifecycle, crashes). Flag loading has no opt-out check, and a code comment says "Opt-out gates
    capture only: identity and flags still follow".
  - **Android** (`PostHog.kt`): `optOut()` sets the flag, clears the error buffer and uninstalls the
    integrations. `reloadFeatureFlags` checks only that the SDK is set up, not the opt-out state.
  - So on both, `optOut()` is the right switch. I read the code. I did not run it. Step 1 proves it.
  - **Surveys stop** while opted out, because they are an integration, and survey answers are
    analytics. I think this is right. Verify it.
  - **The privacy cost to state plainly:** while opted out, the app still asks PostHog for flags.
    That request carries the random install id. It sends no events. Step 1 records what the
    request holds, and the privacy page says it.
  - If a future SDK version changes this, a test in step 7 fails (opt out, then read the flag).
- **Wrong or broken JSON:** the parser ignores the payload and shows nothing. It must never crash
  the app.
- **Long text and large type:** the sheet scrolls and keeps the button in view.

**Events:** `whats_new_shown` (kind new or missing, version), `whats_new_closed`,
`whats_new_update_tapped`. These tell us if people read it and how many update.

**Files, in the style of the picks screen** (names are suggestions):

- iOS: `App/WhatsNewModel.swift` (the rules, no UI), `App/WhatsNewSheet.swift`, a hook in
  `AppModel.swift` after the first screen loads.
- Android: `app/.../whatsnew/WhatsNewModel.kt`, `WhatsNewSheet.kt`, a hook in `AkiApp.kt`.
- The rules function exists once in each language. If it grows, move it into `crates/manga`,
  as the picks matching rule did, so both apps run identical code.

### Plan changes

- **Step 1 (size spike)** now also answers three questions: does a custom delegate work on both
  SDKs, does the Android APK stay under the limit without the surveys module, and do flags still
  load after `optOut()` with no event sent. Prove the last one on a phone: opt out, route the app
  through a proxy, and read the traffic. Expect a `/flags` request and no `/batch` or `/e` request.
  Write down what the `/flags` request holds.
- **Step 4** is the custom survey UI.
- **New step 4b: What's New.** The model and rules with tests, the sheet on both apps, the flag in
  PostHog, then a run on a phone with: latest version (once), old version (daily), new install,
  offline first open, and a bad payload.
- **Step 2** adds the Settings switch and its copy.

### Questions for you

- **Switch default:** on, as I read it, or off until the person agrees?
- **"Once in a lifetime":** once for each version, as I read it?
- **Flags and opt-out: settled.** Flags keep working with analytics off. Nothing to decide, only to
  prove in step 1.

## Spike results (run 2026-12-14, throwaway branch, deleted)

The spike put each SDK into a copy of the app, called its main functions so R8 and the linker keep
the code, and built a release bundle. The code is saved outside the repo, in the session scratchpad
(`spike/saved/`, with `spike.patch`). It is not committed.

### Size: well inside the limits

| App | What | Download size | Change |
| --- | --- | --- | --- |
| Android | Today (no SDK) | 9,080,644 bytes | |
| Android | Core SDK 4.3.4 | 9,429,353 | **+341 KB** |
| Android | Core + surveys module 1.2.0 | 9,524,538 | **+434 KB** |
| iOS | Today (no SDK) | 6,995,511 bytes | |
| iOS | SDK 4.5.5, only the `Surveys` trait | 7,752,949 | **+740 KB** |
| iOS | SDK 4.5.5, all default traits | 8,324,069 | +1,297 KB |

- Android is the size a Play phone downloads, from `bundletool` for an arm64 phone
  (`scripts/size.sh` method). The raw bundle grows from 20.2 MB to 21.0 MB (core) or 21.4 MB (with module).
- iOS is the zip of the unsigned `.app` from a release archive. It is a fair compare between the
  three builds. It is not what the App Store shows, which thins the app further.
- **Turning off session replay and crash reporting saves 557 KB on iOS.** The build log shows only
  `-DSurveys`. The binary has no libwebp and no PLCrashReporter symbols.
- Both are under my limits (1 MB on Android, 1.5 MB on iOS).

### Package traits: the open question is closed

XcodeGen did not need to pass traits. The dependency lives in our local package
(`Packages/AkiManga/Package.swift`, tools version 6.1) as
`.package(url: ".../posthog-ios.git", from: "4.0.0", traits: ["Surveys"])`, in a new target
`AkiAnalytics`. The app depends on that product in `project.yml`. It built and linked. The wrapper
file should live in that target.

### Flags work with analytics off: proved on both

A fake PostHog server on this Mac logged every request. Each app called `optOut()`, then captured an
event, then reloaded flags.

- **Android emulator:** before opt-out: one events request and one flags request. After `optOut()`:
  a flags request, **zero events requests**, and the flag payload was read correctly. After a
  restart (opt-out saved): flags requested twice, zero events, payload read.
- **iOS simulator:** before opt-out: one events request (`spike_before`). After `optOut()`: a flags
  request, **zero events requests**, payload read. After a restart: flags requested twice, zero
  events requests. (The payload print after the restart was lost from my log. The flag request
  itself went out.)
- `isOptOut()` returned true throughout and the opt-out survived a restart on both.

### What the flags request holds while opted out

Read from the request body on the Android emulator and the iOS simulator:

- The random install id (as `distinct_id`, and again as `$anon_distinct_id`) and a device id.
- The app version and build, the platform name and version, the device type (Mobile), the SDK name and version.
- The time zone, for example `Asia/Kolkata`.
- `geoip_disable: false`. PostHog can then guess a place from the connection's address.
- Nothing else. No screen, title, search or event.

**Set `disableGeoIp = true` on both apps.** The setting exists on both SDKs and covers flag
requests as well as events. This matches the desktop app (`$geoip_disable`). The Settings note and
the privacy page must list what the flag request sends: install id, app version, system version and time zone.

### What changed in the plan because of the spike

- The size risk is small. Keep the iOS traits off (two of three).
- Put the iOS SDK in the local package, in its own target.
- Android: the surveys module is a small cost. The reason to skip it is the look, so skipping it is optional.
- New config line on both apps: `disableGeoIp = true`.
- Step 1 is done. The size spike has no blockers. The next step is step 2.

## Step 2 built (2026-12-14, branch `posthog-analytics`, not committed)

Done on both apps: the wrapper, start-up, the Settings switch and its copy.

- **Wrapper.** iOS: `Packages/AkiManga/Sources/AkiAnalytics/Analytics.swift` (own target, so the traits stay in the package). Android: `app/.../analytics/Analytics.kt`. Both have `start`, `track` and `setEnabled`. Nothing sends until `start` runs, and `start` does nothing without a token.
- **Token.** It is not a secret. iOS reads `PostHogToken` and `PostHogHost` from `Info.plist`, filled from the build settings `POSTHOG_TOKEN` and `POSTHOG_HOST`. Android reads `BuildConfig` filled from the same environment variables. `scripts/testflight.sh` passes `POSTHOG_TOKEN` through. **A build without a token never reports**, so a local or debug build is silent.
- **SDK settings (both).** No automatic screens, lifecycle events, taps or deep links. No replay. No person profiles. `disableGeoIp = true`. A property `app = manga` goes on every event. iOS keeps only the `Surveys` trait.
- **Switch.** `shareReports` is a preference that defaults to on. It sits in its own "Help improve Akidev" section above "About". Flipping it calls `optOut()` or `optIn()`. Copy is in `content/manga/copy/settings.json` (`reports`, `reportsSwitch`, `reportsHint`, `reportsFooter`), and the generated files are updated.
- **iOS opt-out store.** The SDK keeps its own saved opt-out, and `persistOptOut` is a private SDK setting, so we do not use it. At start the app sets the SDK to match Settings (`setEnabled(enabled)` right after `setup`). Settings is the one truth.

### What I tested (fake PostHog server, both platforms)

- **On (default):** the first launch sends `app_opened`. Android sends it after its 30 second flush. iOS sends it in about a second.
- **Off, then restart:** only the config and flags requests go out. **No events request.** Proven on both. The switch looks the same on both and the footer copy shows in full.
- **On again, then restart:** `app_opened` is sent again on both. On iOS the SDK held a saved opt-out, and the sync step cleared it.
- **Static checks:** the generated-copy check and the no-text-in-screens check both pass. Both apps compile.
- **Not tested:** a release build with R8 and the real token, the TestFlight script path, dark mode, large text and iPad for the new section, and VoiceOver or TalkBack on the switch.

### Still to do before this ships

- Put `POSTHOG_TOKEN` in the release steps for Play and for TestFlight (the iOS script already passes it through).
- Step 6: the privacy page and the store forms must say what the Settings footer says, including what the flags request sends while reports are off.
- Steps 3 to 5 and 7: events, the survey sheet, What's New, symbol upload, and the airplane-mode test.

## Round 3: the look of "What's New" and surveys (research 2026-12-14)

The first build works but looks bad. What's New is a title with grey cards stacked under it. The
survey sheet cuts off the typed answer when the keyboard opens. This section is the design brief.
I ran 7 Google Images searches and scrolled 2 to 5 screens in each (about 25 screens of results).
I opened two full articles: Plotline's feature announcement examples and Appcues' release notes
examples. I also tried Dribbble and Mobbin. Dribbble's search page loads its pictures lazily, so I
read little from it. Mobbin hides its gallery behind a login, so I could not open it. Most other
sources below I saw only as a thumbnail and a caption in Google Images, so for those I trust the
picture, not the article text.

### What the good examples have in common

**What's New**

1. **One clear hero, then a short list.** Venmo ("Discover what's new on Venmo", swipe pages with
   dots), Netflix Downloads ("Let's get started", big number control, one blue button), WordPress
   ("What's New", version line, 2 to 3 items, one Continue button). The title is large. The rest
   is quiet.
2. **Each item has an icon or a small picture on the left, a bold line, and one grey line under it.**
   WordPress, Apple's own What's New sheet and Apple's HIG all use this. No card around each item.
   Cards around every row is what makes ours feel like a settings list.
3. **One main button, and it is full width.** "Continue" or "Got it". A text button below it is for
   the lesser choice. A close X sits in a corner. Netflix and Duolingo add an exit button on big
   overlays, so people never feel trapped.
4. **Three sizes for three jobs** (Plotline, Userpilot): a full-screen overlay for a big launch
   (Duolingo, Netflix), a half-screen carousel for a feature with a few steps (Headway, with a
   mascot and dots), and a small spotlight or banner for one small thing. We need the first two
   sizes only. Most releases are a list of 2 to 4 items, so the default is the half-height sheet.
5. **Words matter** (Appcues): lead with what the person can do now, bold the feature name, label
   each item New, Improved or Fixed, and keep each item to two or three short sentences.
6. **"You are missing out" is a different mood from "What's new".** It must look like an invitation
   to update, not a warning. Same layout, an accent colour on the button, and the store button first.

**Surveys**

1. **One question on one screen,** with a thin progress bar at the top (Duolingo "Pick a goal":
   progress bar, big tappable rows, a wide green CONTINUE). Never a form with all questions.
2. **Rating:** five faces or stars in a row, large touch targets, the label under the chosen one
   ("Great") (Mobbin and Mopinion examples, Uber trip rating). For 0 to 10 (NPS), eleven number
   chips in two rows or one scroll row, with "Not likely" at the left end and "Extremely likely"
   at the right end (Pendo, 1Flow, Usersnap).
3. **Choice:** each option is a full-width tappable row, the chosen row is filled with the accent.
   For many short options, use wrapped chips (Expedia "What didn't you like?"). A multiple choice
   shows a check at the end of the row.
4. **Open text:** a large rounded field with a placeholder, a character hint, and the submit button
   always visible above the keyboard. Our bug is here.
5. **Skip and close are visible** but quiet. A thank-you state at the end (a check, one sentence,
   then the sheet closes by itself after a short time or on tap).
6. **The sheet grows with the question.** Rating and choice stay at medium height. Open text goes
   full height. The progress bar and the buttons never scroll away.

### Why the input gets cut off (what to fix)

- The sheet has a fixed height and the keyboard covers the field and the submit button.
- Fix on iOS: put the field in a `ScrollView`, use the keyboard-safe area (`.scrollDismissesKeyboard`,
  `safeAreaInset(edge: .bottom)` for the button bar, `.presentationDetents([.large])` for text).
- Fix on Android: `imePadding()` on the sheet content, `windowInsetsPadding` for the bottom bar,
  `BringIntoViewRequester` for the focused field, and the button bar outside the scrolling part.
- Test with the largest text size and with the keyboard open on a small phone (iPhone SE size and
  a 5-inch Android) before calling it done.

### The design to build

**What's New sheet (both apps, same layout).**

- Half-height sheet that grows to fit, with a grabber. Corner radius from the kit (the app already
  has one radius scale).
- Top: a round icon badge (the app's own icon set, accent colour) or a small hero picture, then the
  title in the large type style, then the version in the muted style ("Version 1.12").
- A list of items, no cards. Each row has an icon in a soft round tile on the left, the bold title,
  one or two lines of muted body, and an optional small tag (New, Improved, Fixed) on the title
  line.
- Bottom bar, always visible: the main button (Got it, or Update in the "missing" case), and for
  "missing" a ghost button "Not now". A close X at the top right on both.
- More than 4 items: the list scrolls and the bottom bar stays. More than 8 items are cut (already
  in the rules).
- Entrance: the normal sheet slide, then the rows fade up one after another (40 ms apart, 200 ms
  each). Reduced motion turns this off.
- "Missing" version: the title is "A newer version is out", the icon is the arrow-up badge, the
  tag on each item is "In the update", and the main button uses the accent fill.

**Payload additions** (optional, old payloads keep working):

```json
{ "title": "…", "items": [ { "icon": "bolt", "tag": "new", "title": "…", "body": "…" } ] }
```

`icon` is a name from a fixed list in the app (about 12 names: bolt, book, bell, sparkle, search,
download, heart, globe, shield, gear, play, star). An unknown name shows the default sparkle. `tag`
is one of `new`, `improved`, `fixed`. Anything else shows no tag. We do not allow images from the
payload in this round: a remote picture adds a network call, a privacy question and a layout that
can break. We can add `hero` later with a placeholder and a size limit.

**Survey sheet (both apps, same layout).**

- Header: a thin progress bar (the accent colour) and a close X. No "Question 1 of 3" text, only
  the bar and a quiet "1/3" for screen readers and sighted people.
- Question text in the Heading style, large and left aligned. A muted description line under it.
- The answer area by type:
  - Rating, 5 faces or stars: 5 large targets (at least 48 pt), the chosen one scales up a little
    and the label shows under the row. 0 to 10: 11 chips with the two end labels.
  - Single choice: full-width rows, the chosen row filled. Tapping a row selects it and enables Next.
  - Multiple choice: the same rows with a check box at the end, and a hint "Pick as many as you like".
  - Open text: a rounded field, at least 4 lines tall, grows to 8, with a placeholder. The sheet
    goes full height and lifts above the keyboard.
  - Link: a large button with the link text, and a ghost "Skip".
- Bottom bar, always visible: a main Next or Submit button, disabled until a required question has
  an answer. A quiet "Skip" for optional questions.
- End: a thank-you state with a check mark, one line from the survey if it has one, and a Done
  button. The sheet closes itself after 2.5 seconds if nobody taps.
- Motion: question to question slides sideways 24 pt with a fade. The progress bar animates.
  Reduced motion uses a plain fade.

**Fixed words** (Next, Submit, Skip, Not now, Got it, Update, Done, Thank you) stay in the copy
files, so the apps stay translatable.

### Order of work

1. iOS agent finishes (it is still running), so both apps have the same logic.
2. Both apps get the new look: `WhatsNewSheet`, `SurveySheet`, one shared small `ProgressBar` and an
   icon-tile component in the kit. The decision code and tests do not change, except the new `icon`
   and `tag` fields in the payload parser and its tests.
3. Test on small phones, large text, dark mode and with the keyboard open. Take screenshots for the
   owner.

### Sources

Opened and read in full:
- Plotline, "5 Mobile App Feature Announcement Examples" (Netflix, Headway; Duolingo, MobiKwik and
  Jar are named in its contents list, and I read the first two examples only)
- Appcues, "13 release notes examples (and what makes them work)", the writing advice part

Seen as thumbnails with captions in Google Images (picture only, article not read):
- Appcues (Venmo "Discover what's new"), Userpilot (modal examples, 3-tier update framework),
  UX Collective ("Sheet, dialog, or snackbar"), Wolt (multi-page bottom sheet), Mopinion, Zonka,
  Usersnap, Pendo and 1Flow (NPS and rating sheets), Dribbble ("User Feedback Form Bottom Sheet",
  "User Review & Rating Flow"), Figma community kits (Bottom Sheet Library, Survey Scale 1-10,
  Rating Scale UI Kit), GitHub (WordPress "What's New" announcement modal)
- Real apps in screenshots: Duolingo (goal picker, progress bar), Uber and Expedia (rating faces
  and reason chips), Netflix (Downloads overlay), WordPress and Venmo (What's New)

### Not checked

- I looked at pictures and read articles. I did not run those apps myself.
- Mobbin and Pageflows need a login, so the best collections of real in-app What's New sheets were
  out of reach.
- I have not mocked the design yet. The next step is to build it and look at screenshots.
