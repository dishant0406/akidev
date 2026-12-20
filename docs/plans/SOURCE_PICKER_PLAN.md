# Source picker plan: never a dead end, the right language, plain words

Status: research and plan only. No code changed. Written 2026-12-20.

The owner reported three things about the web player:

1. A show loads and loads, then the first source fails and the viewer sees an error with a "Choose another source" button.
2. A viewer who is not technical does not know what a "source" is, or which one will play.
3. A film exists in Tamil, Hindi and Malayalam. The app picks one by speed and size, and the viewer who wants Hindi has to dig through the list.

The owner asked for a "ping every source, then play the best one" idea. This plan checks that idea against the code and the data, and proposes what to build instead, in order.

## 1. The short answer

The three complaints are three separate problems. They need three separate fixes, in this order.

1. **Dead ends.** When the server says "nothing playable", the page stops and shows a card. It never tries the next version by itself. This is the cheapest fix and the biggest one. Build it first.
2. **Language.** The app has no idea what language a version is in. It cannot show it, rank by it, or remember what the viewer wants. Build a "language I watch in" setting, show language on every row, and rank by it. Never hide versions that do not name a language.
3. **A simpler picker.** Rewrite the rows in plain words ("Hindi + English, 1080p, 2.4 GB, starts fast") and group them. Do this last, because it is the least urgent and the easiest to get wrong.

"Ping every source" is mostly built already, and the part that is not built is expensive. Section 5 explains why. The plan makes the existing race visible and keeps it going instead.

## 2. What the viewer sees today

This comes from the code, with file and line. A code-mapping pass found most lines. I read the play paths in `play.rs`, `dto.rs`, `api.rs` and the watch page myself.

- **Finding a source.** The page shows "Finding the best source. This can take up to a minute." There is no progress, no count, and no way to act. (`apps/web/src/app/watch/[key]/[id]/page.tsx:193`.) The server allows 75 s plus a 60 s watchdog (`apps/server/src/config.rs:124`, `play.rs:37`). So "loading, loading, loading" can last over two minutes in the worst case.
- **The server already tries more than one.** `race_plan` opens up to 3 torrents at once, one every 6 s, and `try_sources` retries up to 3 times (`play.rs:354`, `stream.rs:454`). It skips releases that failed in the last 5 minutes.
- **Then it gives up.** If all of that fails, the server answers `available: false`. The page shows "No signal / Nothing playable yet" with "Choose another source" and "Try again" (`page.tsx:239`). Nothing continues on its own.
- **Automatic switching exists in one place only.** It runs from the player's `onError`, and only when the `<video>` element reports error code 4, within 60 s, at most 3 times, for a viewer who did not pick a version, and never for a guest (`page.tsx:269`). The hls.js errors (expired stream, 429, other fatal errors) never trigger it. They show a text toast with no button.
- **The picker.** Rows show the title text with dots turned into spaces, plus resolution, codec, size, seeders and indexer names (`components/sources.tsx`, `lib/releases.ts`). There is no language, no sort, no filter. Opening it on the error card starts a search that takes about 10 s the first time.
- **A picked version is pinned.** The server never swaps it for another (`play.rs:681`, `API.md:93`). If it fails, the viewer gets `available: false` again.
- **Language is invisible everywhere.** `Release` and `Choice` have no language field (`crates/core/src/model.rs:362`, `stream.rs:1045`). Only the title's original language is known. There is no setting for the viewer's language. HLS always uses the first audio track (`hls.rs:366`), and the web player has no audio menu.

## 3. Evidence

### Our own numbers (PostHog, web, 30 days)

- 42 plays started and 11 "play pressed". 8 plays failed in the player, so about 1 in 5 starts ended in a failure (5 HLS, 3 file). Failed plays took about 35 s in the earlier baseline.
- `error_shown` for the watch page: 1 event, `play_failed`. Zero `no_source` events. The web never sends `no_source` for the "No signal" card, so **we cannot count how often viewers hit the card the owner is describing.**
- The sample is tiny and may be mostly the owner.
- There is no event for opening the Sources panel, picking a version, or switching automatically. We have no data on what people do after a failure.

**The 16.8 k `/watch/` page views.** I broke them down by day. They are not a steady crowd. About 11 000 of them come from three days (2026-11-20 to 11-22, up to 4 206 in one day). Every one is Chrome on desktop, one view per person, spread over the US, Brazil, Colombia, Vietnam and more. More bursts of 130 to 190 views a day follow on 11-23, 11-25, 12-02 and 12-03. On other days there are 2 to 50 views. A burst of one-view "people" from many countries looks like automated traffic. **This is my reading, not a proof.** It matters for two reasons. First, these views are not a funnel: only 11 play presses and 42 starts happened in the whole period, so almost none of them reached the player. Second, if they are crawlers, they load the watch page, and we should check what that costs the server. That is a separate question.

**Right denominator.** `play_pressed` is the wrong base: 42 plays started and only 11 were pressed, because a title opened from a link or a resume does not press anything. Count outcomes of attempts instead: first frames, player failures, and the no-version card (which we must start sending).

So the evidence for "viewers hit a dead end" is the owner's report plus the code, not a measured rate. Phase 0 adds the events that would measure it.

### Live release data (our API, 12 films, 2026-12-20)

I called `GET /v1/releases` for 12 films. 10 answered. 2 answered "providers could not be reached".

| What I looked at | Result |
| --- | --- |
| Releases whose title names a language or "dual/multi audio" | 30% to 60% on popular titles (Inception 101 of 271, Interstellar 93 of 274, Avengers Endgame 74 of 253). The rest name nothing. My regex counts "multi" tags too, and many of those are French or Spanish ("MULTi VFF"), not Indian languages. The Hindi counts below are stricter: the word "hindi" or "hin" only. |
| Hindi named | 7 to 42 per title on the big titles, 3 of 9 on KGF 2, 8 of 23 on Pushpa 2, 42 of 95 on RRR |
| Tamil, Telugu, Malayalam, Kannada named | RRR: 5 Tamil, 17 Telugu, 5 Malayalam, 2 Kannada. Baahubali 2: 11 Tamil, 13 Telugu, 6 Malayalam. Hollywood titles: 2 to 6 each. |
| Titles with very few releases | KGF 2: 9. Demon Slayer film: 3. Pushpa 2: 23. Choice is thin where it matters most. |

So Hindi is well supplied. South Indian languages exist, mostly for South Indian films. For an English film, a Tamil or Malayalam version is rare. This matches what Reddit says. A language picker will often show an honest "none found" for the smaller languages, and the plan must design for that.

**Two wrong-language examples in the live data.** These are the owner's complaint in both directions.

- **Inception.** The top-ranked release is "Dual Audio [Hindi 5.1 English 5.1] 720p". The server plays audio track 0. If Hindi is the first track, an English viewer gets Hindi by default. I cannot tell from the title which track is first.
- **RRR.** The top two releases are YTS files with no language in the name. They are most likely the original Telugu audio, but the title does not say, and I did not open the files. A Hindi viewer gets that by default and has to find the "Hindi (HQ Line Aud)" row at position 3 or lower, by reading file names.

**How far down is the Hindi row?** For the 10 titles, the first row that names Hindi sits at position 1, 3, 3, 4, 6, 12, 29, 33 and 99, and there is none for the Demon Slayer film. The list has 9 to 285 rows. So a Hindi viewer scrolls past 2 to 98 rows.

**A ranking test on the saved lists.** I tried two rules for a viewer who prefers Hindi. A rows with 5+ seeders or a debrid copy, and not flagged `uncommon`, count as playable.

| Title | Playable Hindi rows | Today's top row | Rule A: health tier first, language second | Rule B: language first among playable |
| --- | --- | --- | --- | --- |
| Interstellar | 6 | other | Hindi 720p, 98 seeders | same |
| KGF 2 | 1 | other | other (Hindi has 3 seeders) | Hindi 1080p, 3 GB |
| Dune | 2 | other | Hindi 2160p, **18.6 GB** | Hindi 1080p, **36.9 GB** |
| Inception | 5 | Hindi 720p | same | same |
| Oppenheimer | **0** | other | would pick an 8.3 GB Hindi row that is flagged `uncommon` (HEVC), so rule A needs the playable check too | no change: no playable Hindi |
| Pushpa 2 | 2 | other | Hindi 720p | same |
| Avengers Endgame | 1 | other | other | Hindi 1080p, 5 seeders |
| Baahubali 2 | 4 | other | other | Hindi 1080p |
| RRR | 13 | other | Hindi 1080p, 2.4 GB | same |
| Demon Slayer film | 0 | other | no change | no change |

What this shows:
- A health tier first rule (A) puts Hindi on top in 5 of the 9 titles that have Hindi rows (Inception already did). In the other 4 it stays in the wrong language because the Hindi row has fewer than 50 seeders and the English rows sit in the top tier, or because the only Hindi rows are not playable. Rule B reaches Hindi in 8 of 9.
- A language first rule (B) wins more often, but on its own it picks absurd files: a 36.9 GB Dune with 15 seeders. The existing "heavy file" and 10-bit demotion in `play.rs` must run before the language step, and a hard size guard is needed.
- Oppenheimer has 7 rows that name Hindi and 0 that are alive. The right answer there is the honest message "No Hindi version found", not a dead row.
- So the rule to build is: playable first (5+ seeders or debrid copy), then language, then health tier and score, all after the existing heavy and 10-bit sort. The numbers come from one day's lists and 10 titles. They are an argument for the rule, not a tuned setting.

**Another quality finding, not part of this request.** For Oppenheimer the second to fourth rows are TELESYNC (camera copies). They rank high because the ranker likes seeders and 1080p. Worth a separate look.

### What people say (Reddit, through Composio)

I read 8 subreddits and 12 threads. The sample leans to Stremio power users, so treat it as a signal for what hurts, not as a count of viewers. I did not find threads from non-technical viewers.

- **Size and speed decide, and "bigger" does not mean "plays".** r/Stremio "What is the point of 30 GB streams?" (310 points, 245 comments). The poster likes 2 to 2.5 GB per hour. Others say 25 GB files buffer on 900 Mbps.
- **Autoplay with no match drops you at the picker.** Stremio matches the next episode by `bingeGroup` (same release group, resolution and encoding). With no match it shows the list. Users ask for "run another stream similar".
- **Language is the most repeated pain.** "Hindi audio option not available", "Choose or filter by audio language", "Auto-select audio language on anime", "Stremio defaulting to wrong language for streams", "Multi language audio" (tracks show as Track 1 and Track 2). Replies say the language comes from parsing the file name, and mislabelled files show the wrong language.
- **Regional dubs are rare on public indexers.** Users are told they are stuck.
- **"Switch source" is the standard advice** for codec errors, missing audio tracks and dead streams. That is exactly the step a non-technical viewer cannot do, which supports doing it for them.

### What other products do (web)

- **Plex and Jellyfin choose the audio track inside one file** by the account's preferred language. They do not choose between separate language versions. Jellyfin forum users say which version is "default" is arbitrary, and a common workaround is to merge versions into one multi-audio file.
- **Netflix** sets one profile language that sets the default audio and subtitles, and lets you override per title.
- **Stremio** exposes `bingeGroup` so one choice carries over to the next episode.
- **AIOStreams** (a Stremio add-on that merges sources) has "prioritised languages", which sort, and "excluded languages". A community guide describes a "required languages" setting that hides everything else, and warns it also hides streams with no language tag and "multi" streams. This agrees with our rule: rank, do not filter.
- **Generic players** cap their fallback (VePlayer has a `maxFallbackRound` option, to stop endless retries) and show a message only after all options fail. I found no study on whether a visible "trying another" notice beats a silent switch, so the plan shows it and measures it.
- I could not find research on choice overload for source lists, or a tracker-health formula to copy. Those are gaps in this plan.

## 4. Problem framing

This section is inferred from the owner's message and the Reddit threads. It is not from interviews with our viewers.

**Person.** Someone who opens a title and wants to watch it, in a language they understand, tonight. They do not know what a torrent, a release or an indexer is. They may watch on a phone with an average connection.

**Jobs.**
- Functional: start the title in my language, and keep watching without stalls.
- Emotional: not feel that I did something wrong. Not feel stuck.
- Avoid: reading file names, guessing which row will play.

**Problem statement.** A viewer who wants to watch a title in a language they understand needs the app to find a version that plays and speaks their language, because today the app stops at the first failure and cannot tell versions apart by language, which leaves them reading file names and guessing.

## 5. Options (opportunity tree)

Target outcome, in plain terms: **more plays that start and keep playing, in the right language, with no list reading.** The measures are in section 8.

### Opportunity A: a failure ends the session

| Solution | Notes |
| --- | --- |
| A1. After `available: false`, the page calls play again by itself and shows progress ("Trying another version, 2 of 5"). | See "How A1 works" below. It needs one small, additive server field. |
| A2. Treat hls.js fatal errors and "never produced a frame in N seconds" like code 4 and switch. | Covers the failures that today end in a toast. |
| A3. Preload the list while the player runs, so "Choose another version" opens at once. | Helps the viewer who does want to pick. |
| A4. Ping every version before playing (the owner's idea). | See below. Not recommended. |

**How A1 works (checked in `play.rs`, `dto.rs`, `api.rs`).**
- The `available: false` reply is only `{ available, reason }`. It has no release ids, so the page cannot build a `skip` list from it.
- It does not need one. When a release fails inside `/v1/play`, the server already records it in `FailureMemory` for this title and capability, and the next call moves it to the back of the order for 5 minutes (`play.rs:311`, `play.rs:714`). So **a plain second call reaches different releases.** The memory is process-wide, so it also helps the next viewer.
- But `reason` is free text. Some reasons must not loop: "No torrent found", "Source providers could not be reached", "This server has no torrent engine". Others should: "Found releases, but none could be played", "Timed out preparing this source". Matching text on the page would break the first time someone edits a message. So the server adds one field, for example `"retry": true`, set only where another version could help. This is additive. Old clients ignore it. Desktop does not call `/v1/play`.
- So Phase 1 is the web plus one small server field, not web only.

**How long can it take?** One round can run up to 75 s, and the server watchdog adds 60 s (`config.rs:124`, `play.rs:37`). Three rounds in the worst case is several minutes of waiting. That is not acceptable. The plan: at most 2 automatic rounds, a total wait budget on the page (about 2.5 minutes, then the card shows), and the "Choose a version" button visible from the start. Most real failures are quick ("opened, but not playable"). The slow ones are timeouts, and those are the ones to stop early. Whether a retry round should use a shorter deadline is an open question, and it needs a server parameter.

**Load.** Each automatic call counts toward `PLAY_LIMIT_PER_10_MIN` (20). Three rounds per title leave room for about 6 titles in 10 minutes. Decide whether a retry of the same title within a few minutes should count once.

**Earlier decisions.** `docs/plans/PARTY_START_AND_SOURCES_PLAN.md` (2026-10-20) already decided most of this: step 3.2 retries when playing fails ("Trying another source…"), and step 3.3 says a picked release that fails offers "Try the next best" first and never replaces a pick silently. Its note says steps 3.1 to 3.4 were implemented. The web page I read does only the video error code 4 part, and I found no "Try the next best" button. So this plan finishes work that was decided, and I have not checked what shipped on desktop. It does not reverse the party rule.

**Why not A4.** The versions are torrents. A "ping" means the server opens each one and reads the start of the file. `race_plan` already does this, 3 at a time, and the server has only 4 search slots, a limit of 20 plays per 10 minutes per client (`config.rs:137`), and an optional daily byte cap. Probing 20 or more versions for each play press would use all of that for one viewer, and it would slow the start for everyone. The cheap signals we already have are `cached` (the debrid service holds it, so it starts at once), seeders and size. Use them to rank. Keep the real test for the one or two versions that are about to play.

The new part of the owner's idea, and the part worth keeping, is that the viewer never has to start over. A1 gives exactly that.

### Opportunity B: the app cannot tell versions apart by language

| Solution | Notes |
| --- | --- |
| B1. Read the language from the title text, in the server, and send it as data (`languages`, `dual`). Show it on rows. | Words already live in `sources.json` (`languages.rs`). Today only 8 languages have words, and Malayalam has none. Needs more words, as data, not code. |
| B2. A "language I watch in" setting, saved in the browser. Rank by it. | Rank and group. Do not hide anything. |
| B3. Read the real audio tracks from the file, and let the viewer switch tracks in the player. | The only way to be sure. Needs the server to report tracks and map the chosen one. Same as the unbuilt audio item in `WEB_PLAYER_PLAN.md`. Needs a test on a real multi-audio file first. |

Rules for B, from earlier decisions in `docs/design.md` (around lines 643 and 655):
- **Rank and group, never filter.** The design doc already rejected "a blanket language filter" because it hides valid packs that do not name their language. The live data agrees: 40% to 70% of releases name nothing.
- **Keep an "unknown" group.** Many unnamed releases are the original audio (RRR is a good example). Say so in words ("Original audio").
- **One word list.** The design doc rejected a second language table for ranking. B1 extends the same `languages` data.
- **A language from a title is a claim.** Say "Hindi" only when the title says it. For dual audio, the first track decides what plays. Until B3 exists, the dual-audio row must say "Hindi + English" and not promise which one you hear first.

### Opportunity C: the list is unreadable

| Solution | Notes |
| --- | --- |
| C1. Plain rows: language first, then quality in words, then size and a start hint. File names and indexer names move behind "Details". | The data already has resolution, size, cached, pack. |
| C2. Chips at the top: the languages found, with counts. Tapping one filters the view, with an "All" chip. | A view filter the viewer controls is fine. It is different from a hidden server filter. |
| C3. A sort: "Best", "Smallest", "Most people". | Answers "by size in GB or by my speed". |
| C4. Tell the viewer their speed. | `navigator.connection` is not in Safari or Firefox. A better signal is measured throughput from earlier plays. Treat it as an experiment, not a promise. |

### Scoring (1 to 5, higher is better)

| Solution | Effort | Impact | Evidence | Total |
| --- | --- | --- | --- | --- |
| A1 retry by itself (needs a `retry` field) | 4 | 5 | 4 | 13 |
| A2 hls.js errors switch too | 4 | 4 | 3 | 11 |
| B1 language from title as data | 3 | 4 | 5 | 12 |
| B2 language setting and ranking | 3 | 5 | 5 | 13 |
| C1 plain rows | 4 | 3 | 4 | 11 |
| C2 and C3 chips and sort | 3 | 3 | 4 | 10 |
| B3 real audio tracks | 1 | 5 | 4 | 10 |
| A4 probe every version | 1 | 2 | 2 | 5 |

## 6. Recommendation and phases

### Phase 0: measure (small, do with Phase 1)

Add the events in section 8. Fill the two fields that are declared but never sent (`playback_failed.stage = no_source`, `playback_started.first_frame_ms`). Without this we cannot tell if a phase worked.

### Phase 1: never a dead end (web, plus one additive server field)

- The server adds `retry: true` to `available: false` replies where another version could help.
- When `/v1/play` answers `available: false` with `retry`, and the viewer did not pick a version and is not a guest, the page asks again. Failed releases are already pushed back by the server. It does this at most 2 times, inside a total wait budget, then shows the card.
- Treat hls.js fatal errors, and "no first frame after N seconds", as failures to switch on (A2).
- The waiting screen shows what is happening: "Finding a version that plays. Tried 2." and a "Choose a version" button from the start (A3).
- The failure card says one plain thing and has one main button: "Try another version". The list is a second button.
- Check before building: each automatic call counts toward `PLAY_LIMIT_PER_10_MIN` (20). Decide whether a retry of the same title counts once.

### Phase 2: language (server and web)

- Server: add `languages` and `dual` to `Choice` (the data the picker reads). Compute them from the title with the words in `sources.json`. Add Malayalam, Kannada, Bengali, Marathi and the main Indian languages as data. `Choice` is shared with desktop and the TV app, so they only get a new field they do not read.
- Server: in `/v1/play`, if the request carries the viewer's language, reorder with this rule (see the ranking test in section 3): playable rows first (5+ seeders or a debrid copy, not `uncommon`), then rows that name the language, then the health tier and score as today. Run it after the existing heavy-file and 10-bit sort, so a 37 GB file never wins on language alone. Keep a pinned release pinned. Do not touch `crates/core` ranking, so desktop and TV are not affected.
- The `PlayBody` has `deny_unknown_fields`, so the new `language` field needs a server release before the web sends it. It is a short code, validated against the word list.
- Web: a "Language I watch in" setting, saved in the browser, with a first-play prompt only when the title has releases in more than one language. The player shows a line when it could not honour the setting: "No Hindi version found. Playing the original audio."
- Test on a real multi-audio file before B3 (see section 9).

### Phase 3: a readable picker (web)

- Rows in plain words, language chips, a sort, details folded away. Copy is in section 7.
- Use "version" in viewer-facing text and keep "source" for developers. This changes existing copy ("Sources", "Choose another source"). It is an owner decision.

### Phase 4: real audio tracks (needs a feasibility test)

- Server reports the audio tracks it probed, with language and codec. HLS maps the chosen track. The player gets an "Audio" menu. This also fixes the dual-audio ambiguity in Phase 2. It is the same item as the audio menu in `docs/plans/WEB_PLAYER_PLAN.md`.

## 7. Draft copy (for review, not final)

Written to follow the product's plain voice: sentence case, a verb first on buttons, no "oops", say what happened and what to do.

- Waiting, first tries: "Finding a version that plays" / "This can take a minute."
- Waiting, after a failure: "That one did not start. Trying another version. Tried 2 so far." with a "Choose a version" button.
- Failure card, after the limit: title "We could not start this" / body "We tried 5 versions and none of them played. This is usually a busy time for that title." / buttons "Try again" and "Choose a version".
- Language line in the player: "Playing in Hindi" and, when it cannot match, "No Hindi version found. Playing the original audio."
- Row: "Hindi + English · 1080p · 2.4 GB" with a small tag "Starts fast" when `cached` is true, and "Large file" above a size limit that depends on runtime.
- Chips: "All", "Hindi (19)", "English", "Tamil (6)", "Not stated (120)". The last one is the honest name for releases that say nothing.
- Details (folded): the full file name, the seeders, the indexer names.

## 8. Analytics and privacy

Per the project rule, every new screen and action gets an event in `content/analytics/events.json`, then `python3 content/analytics/generate.py`, then the generated function. Never write a name as a string.

New events (web), with properties that are fixed values or numbers only:
- `version_switched`: `reason` (enum: `failed`, `stalled`, `viewer`), `tries` (int), `automatic` (bool).
- `versions_opened`: `from` (enum: `player`, `error_card`, `waiting`).
- `version_picked`: `how` (enum: `row`, `language_chip`, `try_another`), `position` (int).
- `language_preference_set`: `language` (code, a short id).
- `language_match`: `result` (enum: `matched`, `original_only`, `none_named`).

Also send the two fields that exist but are empty: `playback_failed.stage = no_source` and `playback_started.first_frame_ms`.

**Privacy.** The web privacy page lists what the web may send. A preferred language code and "a version was switched" are not on it today. The privacy page (`apps/web/src/app/privacy/page.tsx`) must change in the same change. Never send release hashes, release titles, indexer names or search words.

**Success measures** (set a baseline in Phase 0, because today the numbers are tiny and noisy, and exclude the bot-like page views from section 3):
- Share of attempts that reach a first frame. An attempt is a first frame, a player failure or a no-version card. Do not use play presses: only 11 of 42 starts had one.
- Share of failures that end in a switch and then a first frame, with no click.
- For viewers with a language set, share of plays that match it.
- Time from play press to first frame, and its 90th percentile.

## 9. Risks and what is not verified

- **Real failure rate.** Not measured. The sample is tiny. Phase 0 fixes this.
- **Dual audio order.** I cannot tell from a title which audio track is first. B3 is the only real fix. The probe at delivery time may already read tracks. I have not checked whether it returns languages. Test with a real multi-audio MKV, not an assumption.
- **Word lists.** Only 8 languages have release words today. The language counts above come from my own regex on 10 titles, not from the product's parser. Real coverage will differ.
- **Mislabelled files.** A file can name a language and not contain it. Rank by it and say it plainly, never promise.
- **Server load.** A client `skip` loop must not hit the 20 per 10 minutes limit or hold search slots longer. Check before Phase 1 ships.
- **Party.** The host chooses the version and guests never switch alone. Keep that. Automatic switching stays off for guests. A host that switches already moves the party (`page.tsx:151`). Show the party that the host is trying another version, so guests do not think it hung. Also decide whether the language setting applies to the host only.
- **Pinned release.** A picked version is never replaced. Keep it, but when it fails, offer "Try another version" with one tap. Changing the pinned rule is an owner decision.
- **Ranking scope.** Ranking in `crates/core` also changes desktop and the TV app. This plan keeps the change in the server and web.
- **Research gaps.** I found no interviews with our own viewers, no non-technical Reddit threads, no choice-overload study, no study of visible versus silent fallback, and no tracker-health formula. Section 3 is a signal, not proof. I ran 6 web searches in total.
- **Possible bot traffic.** If the page-view bursts are crawlers, check what they cost the server. This is outside this plan.
- **The `retry` field and the `language` field are server changes.** The server and web deploy together through one workflow, but an old cached web page can talk to a new server. Both fields are additive, so this is safe.
- **Not touched:** desktop and TV pickers. They use the same data but have their own UI.

## 10. Questions for the owner

1. Is "version" the right word for viewers, in place of "source"?
2. How many automatic tries before the card shows (a plan of 3 rounds is about 9 versions)?
3. Should a picked version still be pinned when it fails, or may "Try another version" take over?
4. Which languages go in the first word list (Hindi, Tamil, Telugu, Malayalam, Kannada, Bengali, Marathi, others)?
5. Should the language prompt appear on first play, or only in Settings?
6. Are the TELESYNC rows (camera copies) in the top ranks worth a separate fix?

## 11. How to verify when built

- Unit tests: language parsing on real titles from section 3, ranking with and without a language, `skip` loop limits.
- A real failing release (a dead hash) must lead to a switch and a first frame with no click.
- A pinned release that fails must not be replaced by itself.
- A party host switch must reach the guests, and a guest never switches alone.
- Phone layout of the new rows, and the "none found" state.
- `npm test`, `npx tsc --noEmit`, `npm run lint`, `npm run build`, `cargo test -p akidev`, `python3 content/analytics/generate.py --check`.

## 12. What was built (2026-12-20)

Built: Phase 0 (events), Phase 1 (retry, waiting screen, failure card, no-picture timer), Phase 2 (language data, saved language, ranking) and Phase 3 (the "Versions" picker). The design notes are in `docs/design.md` and the flow in `docs/flow.md`. The server fields are in `apps/server/API.md`.

Decisions taken without waiting for the owner (questions in section 10): the word is "version"; 2 automatic retries within 150 s; "Try another version" on the failure card may replace a version the viewer picked, and only on a tap; the language list is whatever the sources document names (Malayalam, Kannada and Marathi have no words there yet).

Not built: Phase 4 (real audio tracks) and the speed estimate on a row. Also not done from Phase 0: `first_frame_ms` on `playback_started`. `playback_ended` already carries the first-frame time, so a second copy was not added.

To publish in the sources document (outside this repo) so those languages match: a `words` list for `ml`, `kn`, `mr` (and `bn`, `pa`, `gu` if wanted): the plain names and the usual short forms in release titles, for example `malayalam` and `mal` for `ml`. Check each short form against real titles first: a short form that is also an English word (such as `mal`) must not be added.
