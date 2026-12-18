# Phone apps: what the first week of data says, and the plan (17 December 2026)

This plan reads three days of PostHog data from the iOS and Android manga apps, the survey answers, the Play Console numbers and the Play reviews. It then applies the PM skills (voice of customer, journey map, opportunity tree, ICE scoring, growth triage) to find where people get stuck and what to build first.

Goal used for this plan (my assumption, please confirm): **more new manga readers who finish a chapter in their first sessions and come back within 7 days.**

## The short version

1. People who like the app like it a lot. 12 of 12 survey answers are 4 or 5 stars, and the 3 Play reviews are 5 stars. The problem is not "people dislike it". The problem is that too many people never reach a first chapter.
2. The biggest leak is before the first chapter. Of 28 new manga readers who could be followed for a full day, 54% opened a series, 50% started a chapter and 25% finished one. Play also shows fewer first opens (149) than new devices (261) in 28 days, but the two numbers are on different bases, so I do not use their ratio.
3. Finding something to read is weak. "Finding series" is the top survey answer (4 of 8). 26 of 76 searches inside one source found nothing. The Home screen is a list of third-party sources, and when one fails, the app only says "other".
4. We cannot see why things fail. About 3 of 4 `error_shown` events say `other`. The "list added" and "source installed" events are almost always `ok = true`, even when the add sheets show errors. This is the first thing to fix, because every other decision rests on it.
5. A habit signal exists. People who added a series to the library (or finished a chapter) came back about 3 times as often as people who did not. This is an association, not proof. It points to "get people to a library with 1 series and 1 finished chapter, fast".
6. Growth is small and almost all from links, not from store search. Of 261 new Android devices in 28 days, 212 (81%) were "paid and direct" and 45 (17%) came from Play explore. iOS had 42 first-time downloads. A rating prompt and the store text work in the growth plan are still not built.

## How far to trust this (read first)

| Source | What it covers | Weak points |
|---|---|---|
| PostHog, 14 to 17 Dec | about 103 people with reports on (4 emulator ids removed from every number below) | Reports are optional. Tiny numbers (about 45 Android and 10 iOS people a day). Cohort sizes are 28 and 68. A one-session person may lose their last events before they are sent (not checked). |
| Survey | 28 shown, 12 answered, 16 closed (57%) | Only people who finished a chapter see it. It cannot speak for people who left early. The first answer came 20 minutes after launch from a Pixel 10a, which may be a test phone. The emulator and simulator answers came before launch (the old demo survey), so they are not in the 12. |
| Play Console, 28 days | new devices, first opens, active devices, traffic source | The metrics use different bases (the page shows +999% for new devices and +20% for first opens). The 7-day retention shows a bare "19" with no unit. Android vitals say "data unavailable" (too few users). |
| App Store Connect, 30 days to 15 Dec | downloads, impressions, product page views | Retention and crash data say "not enough data". |
| Play reviews | 3 reviews, all 5 stars | One review lists bugs. Three reviews are not a theme. |
| Server count of source-list fetches | 270 to 420 a day lately, almost all from India | Counts fetches, not people. Includes people with reports off. |

I could not check if the 9 listed sources are up. My own network returns a "Web Page Blocked" 503 page from a filter on this machine, so that test proves nothing about the sites or about users' networks. I also could not read Play uninstall numbers.

## What the data says

### Reach and installs

Play Console, last 28 days (Android):
- Store impressions 1,030. New devices 261. First opens 149. Active devices 145. These are on different bases, so I do not divide one by another.
- Where the 261 came from: paid and direct links 212 (81%), Google Play explore 45 (17%), not attributed 4. Play search is not a separate source in this report, so store search is a very small door today.
- The store page converts 65% of visitors. That is high, so most visitors already came from a link and wanted the app.
- Installed devices went from 49 (6 Dec) to 167 (15 Dec), and 96% are in India. 167 installed against 261 new devices suggests many people removed the app, but I could not read uninstall numbers.

App Store Connect, 30 days to 15 December (iOS): 42 first-time downloads, 1,320 impressions, 117 product page views, 3.95% conversion, 24 updates. iOS is about one seventh of the Android downloads. Retention and crashes: not enough data (one crash on 1.11).

Server count of source-list fetches (counts fetches, not people, and includes people with reports off): about 270 to 420 a day lately. It was 720 on 13 Dec and 830 on 14 Dec. I do not know why. On 14 Dec most of it came in one hour (307 fetches at 16:00 UTC, 21:30 IST), and my own emulator tests ran on that day at 15:23 to 16:06 UTC and 22:39 to 22:59 UTC. My tests cannot make 300 fetches, so the cause is unexplained. It may be a post, or part of it may be my own work. I do not use it as proof of reach.

### First minute (the biggest leak)

New manga readers (reader kind chosen for the first time, 14 to 16 Dec morning, emulators removed, n = 28, followed at least a full day):

| Step | People | Share |
|---|---|---|
| Chose manga | 28 | 100% |
| Added the Akidev source list | 22 | 79% |
| Opened a series | 15 | 54% |
| Started a chapter | 14 | 50% |
| Finished a chapter | 7 | 25% |
| Came back on a later day | 4 | 14% |

For all 68 new people (some too new to come back) the same steps read 82%, 65%, 56%, 29% and 21%. Of the 68, 30 never started a chapter, and 9 of those left on the first "Welcome" screen after about 24 seconds. 12 of the 68 never added the source list. A person who opens the app once and leaves may lose their last events, so the Welcome number could be a little high. I did not check the flush settings.

In plain words: about half of the people who start do not reach a series. Play also shows fewer first opens than new devices. We do not yet know why.

### Errors and sources

- 53 of about 103 people saw an `error_shown` event. 279 events in total (emulators removed). 211 (76%) are kind `other`, about 1 in 6 are `network`, and 19 are `blocked`.
- `other` is the catch-all for every failure that is not a site check page or "cannot reach". An HTTP 503 from a site, or from a school or office filter page, lands here.
- Where it comes from in the code: on Home, `FeedModel.loadAll` asks every installed source for its popular and latest lists (4 at a time, skipping lists a source does not have) and passes each failure to `AppModel.report()`. That calls `describe()`, which sends `error_shown`. The app keeps one event for the same screen and kind in 10 seconds, so the counts are per load of Home, not per person. Home is the top place (61 `other` and 29 `network`), then the series screen (55) and the two add sheets (35 and 17).
- `source_list_added` and `source_installed` are 100% `ok = true`. On Android the Welcome button sends `ok = true` after the list loads, and the `catch` that runs when the add or an install fails sends no event (`AppModel.kt:196-215`, `RepoAddSheet.kt:87`). iOS sends `ok = false` for a failed list add in its `catch` (`AppModel.swift:233`) but not for a failed single install. So failures on Android are invisible.
- The cause is not known. Likely reasons are sites that are down or Cloudflare-checked, but I could not test the sources from a clean network. An HTTP 503 (from a site or from any filter page) is counted as `other`.
- I did not use the error table to claim "errors make people leave". People who stay longer see more errors, so the numbers cannot say that.

### Reading

- 99% of chapters start in strip (webtoon) mode. Paged and right-to-left are almost unused. The audience reads manhwa.
- `chapter_started` fires by itself right after `chapter_finished` (auto-continue). 34% of starts come within a minute of the last one. So "started" overstates how many chapters people chose. The finish rate (about 53%) is not reliable. The median person finishes 42% of the chapters they start.
- Library use is heavy: 193 "added" by 24 people (about 8 each) and only 19 "removed".
- Series open from: Home 444, search 192, updates 41, library 40, history 11, picks 8.
- Association with coming back (5-day window, people first seen by 16 Dec): finished a chapter 69% came back, 18% did not (n = 32 and 51). Added to library 78% against 26% (n = 18 and 65). People who come back have more time to do things, so this is not proof.

### Finding things

- 26 of 76 searches inside one source returned 0 results (34%). Searches across all sources: 3 of 78 were empty.
- "Finding series" was the top survey answer: 4 of 8 who answered the question.
- The "People are talking about" screen was opened by 15 people through one icon. Only 8 series opens came from picks, and 4 people started reading from there. It is a small channel so far, mostly "new" manhwa.

### Survey (12 answers)

- Rating: seven 5s and five 4s. Read most: "A bit of everything" 6, manhwa 5, manhua 1. Improve first: finding series 4, downloads 1, the reader 1, speed 1, something else 1.
- 16 closed the survey without answering (57%). The sheet is shown right after a finished chapter, which is a good moment, but it cannot reach people who never finish one.

### Reviews and the bookmark report

- Review (17 Dec, 5 stars): "quite a lot bugs and sometimes ui doesn't work for ex. bookmark feature", plus "customisable features" and "more clean". Two more reviews (5 stars) praise the UI and the price.
- I did not run the app to reproduce the bookmark problem. In the code I found:
  - **One icon, three jobs.** `bookmark` and `bookmark-solid` mean "add to library" on the series screen (`SeriesScreen.kt:196`), "mark this page" in the reader (`ReaderScreen.kt:154`), and "note" in books (`BookPageView.kt:238`). A person who taps the reader bookmark may expect the series to join the library.
  - **The page mark follows the page.** In strip mode the mark belongs to the page at the top of the screen, so the icon turns off as you scroll.
  - **Failures are silent.** `toggleBookmark()` wraps the save in `runCatching` and shows nothing if it fails.
- **Status, 18 Dec: reproduced on the Android emulator against a local test site, then fixed on both apps (uncommitted).**
  - Saving works: a mark shows in the Bookmarks tab and opens at its page.
  - The icon flipped back to plain when the page on screen changed. Now the button stays yellow while any page of the chapter is marked (solid glyph: this page, empty glyph: another page).
  - A mark whose chapter the site dropped was kept but hidden. Now it shows as "Chapter not in the list", cannot be opened, and can be removed. The old code hid these on purpose, so this reverses a design choice.
  - Not changed: the shared icon for "add to library" (item 7 stays open), and silent save errors (no save failed in the test).
  - Not tested: iOS "this page marked" state, add or remove while another page is marked, a real source, pictures of different heights.

### iOS

- 18 people. 9 new readers only, so I cannot read an iOS funnel. 271 of 291 `$rageclick` events came from two people at 7 or 8 a minute while reading. They sit between `chapter_finished` and `chapter_started`, so it is almost certainly normal tapping in the reader, not a bug. The events carry touch position, screen size and device details, and no element text, so no titles leak. `$device_name` is a generic "iPhone" on iOS and a device codename on Android. They are noise for the dashboards.

## Journey map (new manga reader, Android, India)

| Stage | What they do | What they feel (inference) | Where we see it | Leak |
|---|---|---|---|---|
| Hear | See a reel, post or link | Curious, wary of "piracy apps" | 81% of Android installs are paid and direct | Source unknown, no tagged links |
| Install | Open the Play page | Convinced by the link | 65% store conversion | Fewer first opens than new devices (different bases) |
| First open | Pick manga or books, see Welcome | "Where is the content?" | 9 of 68 stall on Welcome in 24 s | 21% do not add the list |
| First read | Home, search, open a series | Hopeful, then stuck if a source fails | `error_shown` on Home, 34% empty source searches | 50% start a chapter |
| Habit | Add to library, read on | Hooked once a series is saved | Library adds, finish to return link | 14% to 21% return |
| Advocate | Review, share | Delighted | 3 reviews, all 5 stars | No rating prompt, 4 ratings in all |

## Opportunity tree

Outcome: raise "new reader finishes a chapter and returns on a later day" from about 14% to 25% over the next releases. This target is my guess. The data is too thin to fix it better.

**Opportunity A: People cannot find something to read quickly.** Evidence: top survey answer, empty searches, Home errors, 54% open a series.
- A1. Check the default search scope first: Home has an "All sources" option, but the saved scope may be one source. Make "all sources" the default if it is not, and say what to do when nothing comes back.
- A2. On the first Home, show a short "start here" row from the Akidev picks, which already carries titles and matches against the person's own sources.
- A3. When a source fails, show one calm line ("2 of 6 sources are not answering") and still show the rest.

**Opportunity B: Sources fail and we cannot tell why.** Evidence: 3 of 4 errors are `other`, `ok` is always true.
- B1. Classify failures where they start, in the Rust core, never from text (site check, blocked or filtered network, HTTP 4xx and 5xx, page changed, no results).
- B2. A daily source-health job in the `manga-sources` repo (GitHub Actions) that tests every source in the Akidev list from a clean network, and publishes a signed `health.json`. The app then hides or labels sources that are down. This needs no new event about source names. A cloud runner cannot see what Indian networks block, so the `reason` values sent by the phones stay the main signal (add kinds for DNS failure and connection reset).
- B3. Send one `error_shown` per screen the person sees, not one per failed call.

**Opportunity C: The first minute does not lead to a chapter.** Evidence: 9 stalls on Welcome, 50% start a chapter, fewer first opens than new devices in Play.
- C1. Rewrite the Welcome screen: say what Akidev is (a reader, you bring the sources) and give one big "Add Akidev sources" button, then land on Home with something to open.
- C2. After the list is added, jump to a short "pick your first series" step from the picks, so the first chapter is two taps away.
- C3. Find out if installs never open (first launch crash, a long first start, Play Protect warnings). The Play numbers are on different bases, so first confirm the gap is real. Needs Android vitals data and a test on a cheap phone.

**Opportunity D: Small bugs and unclear icons cost trust.** Evidence: the 17 December review, one icon for three jobs.
- D1. Split the icons: a "library" icon for adding a series, a "page marker" icon in the reader.
- D2. Make the page mark persist across strip scrolling and show a toast when a save fails.
- D3. Reproduce the review on a real phone and add tests.

**Opportunity E: Few people discover the app.** Evidence: 45 explore installs in 28 days against 212 from links, 4 ratings. The research and channel list are in `GROWTH_PLAN.md` and still valid.
- E1. Ask for a rating after the third finished chapter (system prompt, no crash in the session).
- E2. Tag store links per source, so we can read installs per channel.
- E3. Finish the store text and categories.

## Priorities (ICE: impact, confidence, ease, each 1 to 5; score is the product)

I used ICE and not RICE because the sample is too small to estimate reach. Confidence is low everywhere, which is why measuring comes first.

| # | Item | Impact | Confidence | Ease | Score |
|---|---|---|---|---|---|
| 1 | Fix events: `ok` is real, classify `other`, one error per screen, drop iOS rageclick, split `chapter_started` auto-continue (B1, B3) | 5 | 5 | 4 | 100 |
| 2 | Rating prompt after the 3rd finished chapter (E1) | 4 | 4 | 4 | 64 |
| 3 | Welcome rewrite and first-series step (C1, C2) | 5 | 3 | 3 | 45 |
| 4 | Calm "some sources are not answering" row on Home (A3) | 4 | 4 | 3 | 48 |
| 5 | Source-health job and `health.json` (B2) | 5 | 3 | 2 | 30 |
| 6 | Default search across all sources, better empty text (A1) | 4 | 3 | 4 | 48 |
| 7 | Icon split and bookmark fixes after reproduction (D1 to D3) | 3 | 4 | 4 | 48 |
| 8 | Tagged store links and store text (E2, E3) | 3 | 4 | 5 | 60 |
| 9 | Confirm and explain the install-to-first-open gap (C3) | 5 | 2 | 2 | 20 |
| 10 | "Start here" row from picks (A2) | 3 | 2 | 3 | 18 |
| 11 | Mihon backup import, widget, new-chapter alerts (from `GROWTH_PLAN.md`) | 4 | 3 | 1 | 12 |

Order: 1, 2, 8, 4, 6, 7, 3, 5, then 9 and 10. Items 1, 2 and 8 are cheap and unblock the rest.

## The plan

### Step 0: this week, no new screens

1. Fix the events (item 1). Add a `reason` to `error_shown` that is a fixed list, set `ok` from the real result, and send one event per error screen. Add the new values to `content/analytics/events.json` first, then run the generator.
2. Switch off the iOS `$rageclick` capture, or filter it in the dashboards.
3. Add a count bucket for reads to `chapter_finished`, so a survey can start "after 3 to 4 reads" in PostHog. This needs a release.
4. Set up the store links with campaign tags (Play referrer, App Store campaign links).
5. Reproduce the bookmark review on a real Android phone. Write down what happens.
6. Add a second survey in PostHog, fired by the event `error_shown`, with fixed choices ("What were you trying to do?"). The CLI tools cannot filter by screen, so set "Home only" in the PostHog screen by hand. It reaches the people the first survey cannot.

### Step 0: status (built, not released)

Built after the review of this plan, on both phone apps. It needs a new release: version 1.12 cannot send these.

- `source_list_added` and `source_installed` now carry an optional `failure` (an `error_kind`). A failed list add or install is now sent on every path, including the Welcome button on Android, which sent nothing before. A failed install after the list was added no longer shows up as a failed list add.
- `welcome_action` (`akidev` or `address`) and `welcome_install_done` (`ok`, how many sources were installed, how many seconds the person waited). A person who sees Welcome and sends no `welcome_action` did not tap.
- `chapter_first_picture` (strip mode, seconds from opening until the first picture shows) and `chapter_left` (the reader is closed before the chapter is finished: how far, how long, whether the page list arrived, whether the chapter was reached by reading on, how many picture loads failed).
- Not done: item 1 still needs the Rust error to carry a type. `failure` will often say `other` until it does, because `MangaError::Failed` holds only text. This is a task of its own (Rust, the generated bindings and both apps).
- Not counted by `chapter_left`: pressing Home, closing the app, or the system ending it. Those readers are the "started, not finished, not left" group. Paged mode on Android does not report picture results (the paged reader draws pictures another way).
- What the data says today (14 Dec to 17 Dec): 73 people saw Welcome. 11 hit an error in the add sheet, and 9 of those 11 later added the list. 13 never added the list and never started a chapter, and 11 of them had no error at all. So most people who leave Welcome do not leave because of an error. Of 67 people who started a chapter, 8 saw a reader failure, and all 8 started a chapter anyway. So a failed page list is not the main reason for unfinished chapters.

### Step 1: release 1.12.x or 1.13

- Rating prompt (item 2).
- Calm sources row on Home (item 4).
- Search across all sources by default, and an empty-result message that names the next step (item 6).
- Icon split and bookmark fixes (item 7).
- Welcome rewrite and first-series step (item 3).

### Step 2: the next two weeks

- Source-health job and `health.json` (item 5). Add a tile to the PostHog dashboard that reads the new `reason` values.
- Read App Store Connect retention and Android vitals again when there is enough data. Check if the install-to-first-open gap is real, and why.
- Test the "start here" row from picks (item 10), only if picks usage stays low.
- Pick a growth channel from `GROWTH_PLAN.md` once the tagged links give a first reading.

### Not now

- New products or new geographies. The core is not working for half the people yet, so growth work comes after the first-minute fixes.
- Mihon backup import, widgets and alerts stay on the list from `GROWTH_PLAN.md`. They matter after the first-minute work.

## How we will know

Read these on the PostHog manga dashboard (2508185) and in the Play Console each week. Baselines are from this plan and are small, so judge changes over two weeks.

| Metric | Baseline | Target |
|---|---|---|
| New manga readers who open a series | 54% (n = 28) | 70% |
| New manga readers who finish a chapter | 25% (n = 28) | 40% |
| Come back on a later day | 14% (n = 28) | 25% |
| Play first opens against new devices, and 7-day retention | read only (bases and unit unclear) | track only |
| Share of `error_shown` that is `other` | 76% | below 20% |
| Searches inside a source with 0 results | 34% | track only |
| Play ratings | 4 | 25 |

## Status of the earlier growth plan

I checked the code on 17 December. Not built yet: the rating prompt, the Mihon backup import, widgets. The tagged store links are not confirmed. So items 1 to 3 of `GROWTH_PLAN.md` are still open and match this plan.

## Open questions for you

1. What happened on 13 and 14 December? A post, a story, a creator, a Meta ad? The source-list fetch count tripled and I cannot tell why. Part of 14 December may be my own testing.
2. Is my goal right (finish a chapter and come back in 7 days), or do you care more about installs?
3. May I make the "reads" count change in the next release (step 0, item 3)?
4. The Pixel 10a that gave the first survey answer: is it yours? If yes, I will remove that answer.

## What I did not verify

- Whether the 9 sources in the Akidev list work from a clean network. My network blocks them.
- The bookmark bug itself. I only read the code.
- iOS funnel and retention (App Store Connect says not enough data).
- What caused the 13 to 14 December fetch count.
- Play uninstalls and the search terms people used.
- Whether a person who opens the app once loses their last events before they are sent.
- Whether the "finished a chapter" link to returning is a cause.
