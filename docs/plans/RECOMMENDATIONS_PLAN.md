# Daily manga picks from Reddit and Instagram

Status: research and plan only. Nothing is built. Written 2026-12-12.

## The idea in one paragraph

Every day a job reads what people are talking about: Reddit threads (r/manga, r/MangaRecommendations and similar) and Instagram reels. It pulls out the manga titles, matches each one to a real title on AniList, counts how often it came up, and writes one small JSON file. The file goes to `sources.akidev.live`, the same place the signed source list lives. The iOS and Android apps read it at start and show a "People are talking about" row. Each pick shows where it came from, with a link to the thread or reel.

The apps never talk to Reddit or Instagram. Only the daily job does.

## What the research found

### Reddit: the hard part

- Reddit closed self-service API keys. New apps need approval first (the "Responsible Builder Policy"). Small and personal apps are reported to be refused often. One source says new public API requests stopped being accepted on 2026-10-31. These come from blogs, not from Reddit, so check Reddit's own pages before you count on this.
- The old trick, adding `.json` to a Reddit URL, is reported to return 403 for logged-out requests since late May 2026. Cloud IPs, including GitHub Actions, are flagged. One source says it could not reproduce the GitHub Actions case. So treat plain scraping from GitHub Actions as likely to fail.
- Reddit says commercial use needs written approval. Akidev has no ads or payments today, so it is probably non-commercial. Ask Reddit if you are unsure.
- **Composio route.** Composio has Reddit tools: `REDDIT_GET_R_TOP`, `REDDIT_RETRIEVE_POST_COMMENTS`, `REDDIT_SEARCH_ACROSS_SUBREDDITS`, `REDDIT_GET_SUBREDDITS_SEARCH`. They run from Composio's servers through the Reddit account you connected there, not from a GitHub IP. This is the most practical path. The cost: it rests on your own Reddit account and on Composio's terms, and Reddit can still change rules. Plan for it to break one day.

### Instagram

- Composio has `GETANYAPI_INSTAGRAM_REELS_SEARCH`, `GETANYAPI_INSTAGRAM_WEB_REELS_SEARCH` and `GETANYAPI_GET_INSTAGRAM_POST`. In the ad research on 2026-12-12 these cost under $0.001 per call (see memory `ad-research-method`).
- The official Instagram API cannot search other people's reels by keyword. Only your own account's media (`INSTAGRAM_GET_IG_USER_MEDIA`) is reachable. So a third-party reader is the only way.
- Law: in Meta v. Bright Data (N.D. Cal., Jan 2024), the judge said Meta's terms do not ban scraping public data while logged out. Meta then dropped the case. This is one district court ruling about contract terms only. It does not cover copyright or privacy law, and it does not cover logged-in tools. Ask a lawyer before you rely on it.
- Be careful with what we keep. We keep counts and a link to the reel. We do not copy the video, the caption text, or the creator's name.

### Matching titles

- Posts say "Berserk", "berserk manga", "the one with Guts", or a typo. A plain keyword match fails.
- Best approach: one cheap LLM call per batch of text, asked to return only manga titles (JSON, no guessing). Then look each title up on AniList and accept it only when the match is close. A reference point from another project: Jaro-Winkler similarity of at least 0.85.
- AniList GraphQL needs no key. The docs say 90 requests per minute, and another page says 30 during a "degraded state". Plan for 30 per minute. Cache every answer, so each title is looked up once.
- AniList gives the id, cover, score and tags. The file stores the id and tags. The app can load the cover itself.

## First test, 2026-12-12 (real calls through Composio)

**Second test, same day (update): Reddit works.** The 429 was a passing limit. `REDDIT_RETRIEVE_REDDIT_POST` (sort `top`, time `day`) returned 10 posts from r/MangaRecommendations. Each post has `id`, `score`, `num_comments`, `created_utc`, `permalink`, `selftext`, `over_18`. The same run tested Instagram with a date filter and reel comments, both worked, for about $0.002 in total.

What the second test showed:

- **The posts are mostly questions** ("Convince me why Land of the Lustrous is worth buying?", "Need recommendations for manga like Hope You're Happy, Lemon"). The titles people recommend are in the **comments**. So reading comments is not optional: it is where the picks are.
- **Instagram comments are rich.** One reel's comments gave "berserk", "insomniacs after school", "goodnight punpun", "aekanaru", "you shine like moonlight". Many are lower case, misspelled or in other languages, so the model must read them, not a keyword match. Comments also hold noise ("Where can I read the Mangas?", GIF text), which the extract step drops.
- **`GETANYAPI_INSTAGRAM_WEB_REELS_SEARCH` with `date_posted: last-week` returned reels from 2026-12-06 to 2026-12-12.** Fields: `caption`, `comments`, `likes`, `createdUtc`, `shortcode`, `url`, `username`, `hashtags`. It gives no view counts (the tool says so). Use `likes` and `comments` to rank reels. It is a "hint", not a hard filter, so check `createdUtc` yourself.
- **Reel comments tool:** `GETANYAPI_INSTAGRAM_POST_COMMENTS`, 15 per page, with a cursor. Fields: `text`, `likes`, `replies`, `createdUtc`, `id`.
- **X (Twitter):** `TWITTER_RECENT_SEARCH` exists (last 7 days). Your X account is not connected in Composio yet, so it is untested.

**First test (before the retry): Reddit failed.** Three calls on two Composio tools (`REDDIT_GET_R_TOP` twice, `REDDIT_RETRIEVE_REDDIT_POST` once) all returned HTTP 429 (too many requests) for r/MangaRecommendations and r/manga. I stopped after three tries. I do not know if this is a passing limit or a block of the shared Composio Reddit app. The reports about Reddit closing access make a block likely, but I did not prove it. Reddit must work before anything else is built. Test again at another time of day, and if it still fails, Reddit may not be possible through Composio.

**Instagram: works, but weaker than hoped.** One call to `GETANYAPI_INSTAGRAM_REELS_SEARCH` for "manga recommendations" returned 7 reels and cost $0.00188. That is cheap. What it showed:

- The `viewCount`, `likeCount` and `commentCount` fields I asked for did not come back, so the score by views is not proven. Read the tool's contract (`GETANYAPI_GET_API_CONTRACT`) to see the real field names.
- Only 3 of the 7 captions named a title (for example Kimi ni Todoke, Undercurrent, Youth is a Love Triangle Loop). The others said "Romance Manga You Need To Read" with the titles shown only inside the video. Captions alone will miss many picks.
- Results are ranked by relevance, not by date, and they mix languages (Spanish, English). A "today" filter needs the web-search variant `GETANYAPI_INSTAGRAM_WEB_REELS_SEARCH`, which has a recency filter. Not tested yet.

What this means: Instagram can feed the list, but as a smaller, noisier source. It needs many keyword searches, a date filter, and it will miss titles that appear only on screen. Reading the video frames would fix that but costs far more. I would not do it in version one.

## Where the file lives and how it is signed

The manga source list already does this. `manga-sources` CI builds a signed list and uploads it to the R2 bucket `akidev-sources` under `read/v1/`. The app pins the signing key (see `docs/design.md`, "Akidev's own signed source list").

Reuse the same pattern for picks:

- Path: `read/v1/picks.json`, next to `index.json`.
- Signed with the same manga key, or a new key only for picks. A new key means the app has to pin it, so decide now.
- The `sources-analytics` worker already sits on `sources.akidev.live/read/*`. It counts only `index.json`, so `picks.json` passes through untouched.
- The upload token can write only that bucket. Use the same one.

## The job

A scheduled GitHub Actions workflow, once a day. Put it in the `manga-sources` repo, which already has the R2 token and the signing key as secrets. A separate repo is cleaner but means copying secrets.

Steps:

1. **Collect.** For each subreddit in a list, get the top posts of the last 24 hours and the top comments of the best threads. Search Instagram reels for a short keyword list. All lists live in a config file in the repo, not in code (see memory `hardcoding-moved-to-config`).
2. **Extract.** Send the text to a small model and ask for manga titles only. Drop anything the model marks as unsure.
3. **Match.** Look each title up on AniList. Accept close matches only. Drop adult-rated titles by default.
4. **Score.** Count mentions. Weight a Reddit comment by its score and a reel by views against followers. Spread across different threads and accounts counts more than one loud post. This stops one account from pushing a title.
5. **Publish.** Keep the top 30 for today, plus a rolling 7-day list. Write `picks.json`, sign it, upload it.
6. **Keep going on failure.** If a source fails, publish with the other. If everything fails, publish nothing. The apps keep yesterday's file.

Secrets: Composio key, the model key, the R2 token, the signing key. All in GitHub secrets.

Rough cost per day, from the numbers above: a few hundred Composio calls (cents), one model call per batch (cents), AniList free. Expect well under a dollar a day. Measure it after the first week.

## The file

```json
{
  "schema": 1,
  "generated": "2026-12-12T03:00:00Z",
  "picks": [
    {
      "anilist": 30002,
      "title": "Berserk",
      "tags": ["Dark Fantasy", "Seinen"],
      "mentions": 14,
      "sources": [
        { "kind": "reddit", "label": "r/manga", "url": "https://www.reddit.com/r/manga/comments/..." },
        { "kind": "instagram", "label": "Instagram reel", "url": "https://www.instagram.com/reel/..." }
      ]
    }
  ]
}
```

Rules for the file:

- No usernames. No comment text. A short label and a link only.
- At most 3 source links per pick.
- The app never loads the source link until the user taps it, so the app makes no call to Reddit or Instagram by itself.

## In the apps

- **Home:** a row "People are talking about" with covers from AniList. Under each cover, a small line such as "Seen in 3 Reddit threads and 2 reels".
- **Tap a pick:** open the title page, with a "Where people saw it" list. Each line opens the thread or reel in the system browser.
- **Reading it:** the app has no source for the title by itself. Tapping "Read" opens global search for that title across the sources the user added. Akidev does not say where to read it. This fits the existing rule that the app ships no pirate sources (see memory `manga-app-native-only` and `docs/plans/MANGA_PLAN.md`).
- **Offline or bad file:** the row is hidden. Nothing else changes.
- **Fetch:** at start and every 6 hours, same as the source list. A copy is used only if its signature is valid and its date is newer.

Files to touch later: `crates/manga` (fetch and check the file, one place, shared by both apps through `manga-ffi`), then a Home row in `apps/manga-ios/App/HomeView.swift` and the matching Android screen. Keep the draw code thin. The Rust side decides.

## Risks and how we handle them

| Risk | What we do |
|---|---|
| Reddit blocks or ends the Composio route | The job publishes with Instagram only, or not at all. Apps keep the last file. |
| Instagram or Reddit terms change | Only counts and links are kept. Remove the source from the config and the next run drops it. |
| Spam and paid promotion pushes a title | Count distinct threads and accounts, not raw mentions. Cap how much one account can add. |
| Wrong match (a title with a common name) | Strict match threshold. Drop what is unsure. Review the first week by hand. |
| Adult content shows on Home | AniList adult flag and tag filter, on by default. |
| App store review | The app hosts no user content and no video. It shows a title, a cover and a link. Check Apple guideline 1.2 and 5.2 wording before you submit. |
| One bad file | Signature check and a size cap in the app. A bad file is ignored. |

## Build order

1. **Prove the data (1 day).** A local script: pull one day of r/manga and r/MangaRecommendations through Composio, extract titles, match on AniList. Look at the list by hand. If the top 20 is good, go on. If not, fix the extract and score steps before anything else.
2. **Instagram (half a day).** Add reels search. Check that it adds new titles and not only noise. Drop it if it does not.
3. **The workflow.** Daily cron, signing, upload to R2. Run it by hand first. Check the file with the app's own checker.
4. **Rust side.** Fetch, verify and cache `picks.json` in `crates/manga`. Tests: bad signature, old date, too big, missing file.
5. **Apps.** The Home row and the title page on iOS, then Android.
6. **Docs.** `docs/design.md` and `docs/flow.md` entries, as the global rules ask.

Done means: the workflow runs by itself for a week, the file validates, both apps show the row, and a bad or missing file changes nothing in the app.

## Which subreddits (a map, not one subreddit)

The job does not hard-code r/MangaRecommendations. A config file in the job's repo, `recs-sources.json`, holds the map. You add a line and the next run uses it. No code change.

```json
{
  "reddit": {
    "subreddits": [
      { "name": "MangaRecommendations", "weight": 1.0, "per_day": 10 },
      { "name": "manga", "weight": 0.6, "per_day": 10 },
      { "name": "manhwa", "weight": 0.8, "per_day": 8 }
    ],
    "search": ["manga recommendation", "manga like"]
  },
  "instagram": { "queries": ["manga recommendations", "manhwa recommendations", "manga you need to read"] },
  "x": { "queries": ["manga recommendation -is:retweet lang:en"] }
}
```

- `weight` says how much to trust a place. A big general subreddit is noisier than a recommendation subreddit.
- `per_day` caps the posts read per subreddit per day, so cost stays flat when the map grows.
- `search` uses `REDDIT_SEARCH_ACROSS_SUBREDDITS`. It finds recommendation threads in subreddits that are not in the map. A subreddit that shows up often there can be added to the map by hand. The job writes such names to a `suggested` list in its log. It never adds one by itself.
- The apps never read this file. Only the job does.

## Reading a reel: the video, the sound, the comments

**Tested 2026-12-12 on one reel** (`DK1wX42BOux`, "Romance Manga You Need To Read", 22 seconds, 465k plays). The captions of such reels do not name the titles. The titles are on the screen.

What works, proven:

1. **Get the video link.** `GETANYAPI_GET_INSTAGRAM_POST` returns `video_url`, a direct MP4 link on Instagram's CDN, together with `likes`, `comments`, `plays`, `reshares`, `duration_seconds`, `has_audio`. The `host_video` option was not needed and its `hosted_url` came back empty. Both calls together cost $0.00095.
2. **Download it.** A plain download of the `video_url` worked with no login (HTTP 200, 2.1 MB). The link is signed and expires, so download right after the call.
3. **Cut frames.** ffmpeg gave 22 frames at 1 per second (the `imageio-ffmpeg` Python package carries ffmpeg, so a GitHub runner needs no install).
4. **Read the text on screen.** Plain OCR (tesseract) on the raw frames was weak. It caught "I sold my life for ten thousand yen" and "Mr. Yano's ordinary days", and missed or garbled much of the rest, because the text is stylised and sits over pictures. Do not use plain OCR. Send 6 to 8 frames in one picture sheet to a small vision model and ask for the titles that appear. I have not run that step yet, but the earlier ad research used the same frame-sheet trick (see memory `ad-research-method`).
5. **Comments** work as shown above, 15 per page, with a cursor.

What is not proven:

- **Speech to text.** I extracted the audio (16 kHz mono WAV, 0.7 MB) and the Whisper model downloaded, but the run failed on a library version mismatch in the Composio sandbox (`av` package). That is a sandbox problem, not a result about Whisper. This reel has only music ("Original audio"), so it would not have helped anyway. Options, to test before building: `faster-whisper` on the GitHub runner (free, CPU, a few seconds per 30-second reel with the tiny or base model), or ElevenLabs speech-to-text (paid, simple). Check current prices before you choose.
- **Cost of the vision step.** Estimate: 1 picture sheet per reel, small model, a fraction of a cent. Measure it.

Order inside the job, per reel, to keep cost low:

1. Search gives the reel list. Skip any shortcode already in `seen.json`.
2. Keep only reels with enough likes or comments (set in the map file).
3. Read the caption and hashtags. If the caption already names three or more titles, skip the video.
4. Otherwise: get the post, download the video, cut frames, read frames with the vision model, transcribe the audio only if `has_audio` and the sound is not "Original audio" with music (a speech check: skip if the voice activity detector finds no speech).
5. Read up to 3 pages of comments.
6. Send caption, frame text, transcript and comments to the title extractor in one batch.
7. Delete the video and the frames. Keep only the titles and the links.

Rules: the video is never stored in the bucket, never sent to the app, and removed from the runner at the end of the step. We keep titles and a link, not the creator's work. Check the video-use terms of your lawyer's choice before you ship. This is the point where this feature touches other people's content most, so keep it as small as the results need.

## Built, 2026-12-12 (in the `manga-sources` repo, uncommitted)

Files: `recs/recs.mjs` (the script, no packages), `recs/recs-sources.json` (the map), `recs/recs.test.mjs`, `.github/workflows/recs.yml` (daily, calls the script, then uploads), `.gitignore`.

- **Composio key.** The key the owner gave starts with `ck_`. It is a *consumer key* for Composio's MCP server (`https://connect.composio.dev/mcp`, header `x-consumer-api-key`), not a REST API key (the REST API answered 401). The script calls the MCP server, tool `COMPOSIO_MULTI_EXECUTE_TOOL`, with no session. Env name: `COMPOSIO_CONSUMER_KEY`. When an answer is large, Composio saves it in its sandbox, and the script reads it back with `COMPOSIO_REMOTE_BASH_TOOL`.
- **Reddit.** The subreddit listing tool was rate limited again (429 after 4 tries), so the script uses `REDDIT_SEARCH_ACROSS_SUBREDDITS` with `subreddit:NAME` for the map and for the wider search. It worked. Comments worked (`REDDIT_RETRIEVE_POST_COMMENTS`).
- **Proven live:** Reddit search and comments, Instagram reel search, speech to text (ElevenLabs reads a test voice correctly), frame sheet (ffmpeg), AniList matching (Berserk, Goodnight Punpun and Mr. Yano's Ordinary Days matched; a made-up nickname did not), signing (the signature is identical to `akidev-manga-cli`, checked with a throwaway key).
- **Not proven yet:** the model step (needs `ANTHROPIC_API_KEY`), so no full run and no top 20 yet; the vision read of a real reel's frames; Instagram comments and post through the key route (they worked through the session connector earlier); X (account not connected, the script skips it); the GitHub workflow itself.
- **Safety in the script:** call caps per run (150 paid, 60 model), same-day replay of paid calls, video links only from Instagram hosts, links built from API ids, no post text, names or links in logs, model output limited to title names that AniList must confirm.
- **Keys needed as GitHub secrets:** `COMPOSIO_CONSUMER_KEY`, `ANTHROPIC_API_KEY`, `ELEVENLABS_API_KEY`, `PICKS_SIGNING_KEY` (new, made with `node recs/recs.mjs keygen FILE`; not the manga key), and the existing `R2_*` ones.

## Decisions made by the owner (2026-12-12)

1. Use the owner's own Reddit, Instagram and X accounts through Composio. Paid Instagram search is approved.
2. Reddit and Instagram both in version one. X is added once the account is connected.
3. Read the full threads and the comment sections, not only the post text. The comments hold the recommendations.
4. Never do the same work twice: the job remembers what it has already read.

## Remembering what was read (dedupe)

The job keeps one small file, `seen.json`, in the same bucket (or committed in the repo; decide at build time). It holds:

- `reddit`: post id -> `{ comments_read, last_read }`
- `instagram`: shortcode -> `{ comments_read, last_read }`
- `x`: post id -> same
- `titles`: lowercase query string -> AniList id (or `null` if no match), so a title is looked up once

Rules:

- A post or reel already in `seen.json` is skipped, unless its comment count grew by more than 25%. Then only the new comments are read (use the cursor or the `created_utc` of the newest comment read).
- Forget entries older than 30 days, so the file stays small.
- A pick keeps a rolling score over 7 days, so a title does not vanish the next day because its thread was already read. The score is added to; it is not recomputed from scratch.
- If a run fails half way, it saves what it finished, so the next run continues and does not pay again.

## Reading the comments

- Reddit: `REDDIT_RETRIEVE_POST_COMMENTS` for the best threads (top 10 posts per subreddit per day), sorted `top`, depth 2. Long threads have "more" placeholders: expand at most 2 batches with `REDDIT_EXPAND_MORE_COMMENTS`. Do not read below a score of 2.
- Instagram: `GETANYAPI_INSTAGRAM_POST_COMMENTS`, at most 3 pages (45 comments) per reel, only for reels with at least 10 comments.
- Send each thread's comments to the model in one batch, with the post as context ("the question was: like Hope You're Happy, Lemon"). A recommendation in a reply to that question counts more than a random mention.
- A comment that names a title counts once per author per thread.

## Still open

1. One signing key for sources and picks, or a new key for picks?
2. Show adult titles never, or behind a setting?
3. Composio in GitHub Actions: use the Composio API key with your connected accounts, or the MCP server. I have not tested the API key route from a GitHub runner. Test it before the workflow is built.

## Sources

- [Reddit API pricing, limits and access in 2026](https://rumoro.dev/blog/reddit-api)
- [Reddit Killed Self-Service API Keys](https://molehill.io/blog/reddit_killed_self-service_api_keys_your_options_for_automated_reddit_integration)
- [Why Reddit blocked unauthenticated JSON in 2026](https://dev.to/tonywangca/why-reddit-blocked-unauthenticated-json-in-2026-and-how-to-still-get-reddit-data-58b9)
- [Reddit API blocked on GitHub Actions](https://www.redditapis.com/blogs/reddit-api-blocked-github-actions-2026)
- [Meta v. Bright Data, Quinn Emanuel](https://www.quinnemanuel.com/the-firm/news-events/client-alert-meta-v-bright-data-significant-decision-for-web-scraping-industry/)
- [Meta v. Bright Data, Zyte](https://www.zyte.com/blog/california-court-meta-ruling/)
- [Meta drops the case, TechCrunch](https://techcrunch.com/2024/02/26/meta-drops-lawsuit-against-web-scraping-firm-bright-data-that-sold-millions-of-instagram-records)
- [AniList rate limiting](https://docs.anilist.co/guide/rate-limiting)

## App side plan (2026-12-12): the "talked about" screen

This replaces the short "In the apps" section above. The job already publishes the signed file (`https://sources.akidev.live/read/v1/picks.json` and `picks.json.sig`). Nothing in the apps reads it yet. This plan makes the iOS and Android manga apps show it.

### What the person sees

1. **Only for people who added Akidev's own source list.** The test is simple: one of the added source lists has an address that starts with `https://sources.akidev.live/read/v1/`. That is the address of the "Add Akidev sources" button. A person who never added it sees nothing new, and the app never asks `sources.akidev.live` for picks.
2. **A new round icon in the search row**, next to the filter icon (sliders) on Home. It is the same round glass button (`AkiIconButton`). Unlike the filter icon, it stays visible when the search is "all sources". The icon is two chat bubbles. That says "people are talking". It is drawn in `design/icons/build.mjs` with the same rules as the others (name `chats`, and `chats-solid`). We do not reuse `sparkles`, which already means something else.
3. **A tap opens a full screen**, titled "People are talking about". On iPhone it zooms out of the icon. On Android it grows out of the icon (container transform). At the top, round pills: All, Manhwa, Manga, Manhua. The chosen pill is yellow, as in the design rules. Under the pills, four rows of covers, in this order: New and talked about, Being read right now, Most talked about this week, Hidden gems. Each cover card shows the title, a small kind chip, the AniList rating and "N threads". A line at the bottom says when the list was made ("Updated 5 hours ago").
4. **A tap on a cover opens the title page**, with the same zoom or grow. It shows:
   - the big cover, the title, and chips: kind, ongoing or finished, start year, rating, genres;
   - **Why people talk about it:** up to 3 rows, each one a Reddit thread or Instagram reel ("r/manhwa", "Instagram reel"). A tap opens the link in the browser. These are the sources you asked for;
   - **Where you can read it:** the app searches every source the person installed, at the same time, and lists each match with the source name. A tap opens the normal series page (`SeriesView` on iOS, `SeriesScreen` on Android). Each source shows its own state: searching, found, "not here", or its own error. A slow source does not hold the others back, the same as global search today;
   - if no installed source has it: "None of your sources has it yet", and a button to the Sources tab.

### Where each piece goes

**Rust core (written once, used by both apps).** Same rule as the rest of the app: the apps draw, the core decides.

- `crates/manga/src/picks.rs` (new): reads `picks.json` and `picks.json.sig` from the Akidev repo's address, and checks the signature with a **public key that is written into the app** (`321c838747a6593258dafb0c1808218215b9fcb3d3c63de1e5bd3ce20bbd1f89`). We pin the key here and do not take it from the list's own index, because a key that a file names for itself proves nothing. It also rejects the file when:
  - the schema number is not 1, or the file is bigger than 256 KB;
  - a cover address is not `https`, or a source link is not on `reddit.com` or `instagram.com`;
  - a title is empty or very long.
  It keeps the last good copy in the app's store, so the screen opens with no network. It asks the network again at most once every 6 hours.
- `crates/manga/src/picks.rs`, second part: `title_matches(wanted_names, found_title) -> bool`. It is the same word-overlap test the job uses (Dice, 0.8), so a search result is accepted by one rule in both apps. It has unit tests.
- `crates/manga-ffi/src/lib.rs`: `engine.picks()` (async, returns lists of picks) and `engine.title_matches(...)`. New records: `PicksView`, `PickList`, `Pick`, `PickSource`.
- The job gets one small change: each pick also carries `names` (up to 4 other names from AniList: romaji, English and synonyms). Source sites often use a different spelling than the title in the list, so one name is not enough to find a title.

**iOS** (`apps/manga-ios/App`): `PicksModel.swift` (loads, caches, kind filter), `PicksView.swift` (the screen), `PickDetailView.swift` (the title page, and the search across sources, shaped like `GlobalSearchModel`), the icon in `HomeView.swift` next to the `sliders` button, and two new route values for `akiDestination`. The transition reuses `akiZoom` and `matchedTransitionSource`.

**Android** (`apps/manga-android/.../manga`): `PicksModel.kt`, `PicksScreen.kt`, `PickDetailScreen.kt`, the icon in `SearchRow` in `HomeScreen.kt` next to the `sliders` button, and `PicksRoute` and `PickRoute` in `app/Routes.kt`.

**Words:** all text goes in `content/manga/copy/home.json`; `content/manga/generate.py` makes `Copy.swift` and the Kotlin copy. The Akidev address prefix goes in config, not in code.

### The transitions (research)

- **iOS.** The standard way is `.matchedTransitionSource(id:in:)` on the tapped view and `.navigationTransition(.zoom(sourceID:in:))` on the screen it opens ([Apple docs](https://developer.apple.com/documentation/swiftui/view/navigationtransition(_:).md)). The app already does this for series, and the minimum iOS version is 26.0. Apple's forums report bugs on iOS 26: a flicker, and the source view that disappears after a swipe back or an interrupted zoom ([thread 807715](https://developer.apple.com/forums/thread/807715), [thread 796805](https://developer.apple.com/forums/thread/796805)). Series already carries this risk. We must test swipe-back and an interrupted zoom on the simulator for both new screens.
- **Android.** Compose has `SharedTransitionLayout` and `sharedBounds()`. The docs name `sharedBounds()` as the tool for the container transform, where the content differs between the two screens ([Android docs](https://developer.android.com/develop/ui/compose/animation/shared-elements)). The app uses its own router (`LocalRouter.push`), and I found no shared transition in it today. So step 1 on Android is to check how the router swaps screens. If it uses `AnimatedContent`, we can add `sharedBounds`. If not, the screens slide in like a series does, and we do the grow effect later. The feature does not depend on it.

### Edge cases

- File missing or the signature does not match: no row of picks; the icon opens a short message ("Picks are not available now"). Nothing else breaks. The app never shows a list that failed the check.
- No network and no saved copy: the same message, with "Try again".
- List older than 3 days (the daily job failed): the screen still shows it, with "Updated 4 days ago", and the "Being read right now" row is hidden because it is no longer true.
- A kind pill with no picks in it: the pill is hidden.
- A person removes the Akidev list: the icon disappears at once, and the saved copy is deleted.
- Adult titles: the job already drops them (`allow_adult: false`). The apps trust this and do not filter again.
- Links from strangers: only `reddit.com` and `instagram.com` links open, in the system browser, never inside the app.
- Privacy: no title or link goes into analytics. At most, a count of "opened the picks screen".

### Build order

1. Job: add `names` to each pick, run the tests, publish once.
2. Rust: `picks.rs` with the pinned key, the checks, the cache and `title_matches`, with tests (a signed fixture, a bad signature, schema 2, a bad link, too big). Then the FFI.
3. Icon: draw `chats` in `design/icons`, build `icons.json`.
4. iOS: model, screen, title page, icon in Home. Run it on the simulator against the live file, in light and dark.
5. Android: the same, on the emulator.
6. Check both transitions, swipe-back, offline, no-Akidev-list, and a title with no matching source.
7. `docs/design.md` and `docs/flow.md` entries, and the quiz.

### Decisions for the owner

1. **The icon.** Two chat bubbles (my pick). Other options: a flame, or a small group of people.
2. **The gate.** "The Akidev source list is added" (my pick), or "any source is installed".
3. **Name of the screen.** "People are talking about" (my pick), or "Trending".
4. **Where the Rust and app work lands.** The branch `book-search-text-kept` has other work. I suggest a new branch from `main`.

## Title page redesign (2026-12-13)

The first version of the title page looked bad (owner's words: "really really bad", and the search too). Three research passes
backed the new design: Dribbble and Behance (about 70 shots, 12 studied), real apps (JustWatch, Apple TV, AniList, Webtoon, Tapas,
Goodreads, Apple Books, Spotify, Mihon) and guidelines (Apple HIG, Material 3, NN/g, Baymard). The notes are in the scratchpad files
`research-dribbble-behance.md`, `research-real-apps.md` and `research-guidelines-search.md`. Numbers there are estimates from screenshots.

**What was wrong:** a huge plain title with a small cover and a cluster of grey chips; no synopsis; no main action; every row flat grey and
without a picture; tiny source names; "Instagram reel" twice in one row; "(Volume)" shown as if it were a second series. The search only sent
the main title, and its match test (letter pairs, 0.8) kept "(Volume)" and "Doom Breaker 2" (a different series) and dropped "Tower of God (Official)".

**New page, top to bottom** (it follows our own series page: a full-width cover and a white sheet that rises over it):
1. Full-width cover with a dark fade, a glass back button, and the title (bold, max 3 lines) with the genres in one line under it.
2. One main action, 52 pt, in the sheet. Searching: a grey status pill with a spinner ("Looking in 8 sources"), not a button. Found: yellow "Read on {Source}". None found or no source: yellow "Add a source". The choice locks at the first exact match, when all sources have answered, or after 6 seconds, so the label never changes under a thumb.
3. Four facts in one soft grey card, label over value: Kind, Status, Year, Rating (and the thread count). No chips.
4. A synopsis, 3 lines with "More" (new: the job now carries a plain-text synopsis of at most 300 characters from AniList).
5. "Why people talk about it": rows with a small tile (a chat icon for Reddit, a play icon for Instagram), the label, and one quiet line.
6. "Where you can read it", last, because it is the only part whose height changes. A status line that is always there ("Searched 3 of 8 sources"). One row per source that has the title: the match's cover (48 x 72), its title, "Source · N chapters", and chips only when needed ("Similar title", "Volumes", "Novel", "+2 more versions"). The extra versions open in a medium sheet. After the first second, new rows are added at the bottom in the order they arrive, and a row on screen never moves. Sources with no match are one quiet line ("Not in 5 sources"). Failed sources are one line with "Try again". If nothing is found: one card, "Not in your sources", with a button to search again.

**Search (in the Rust core, so both apps match the same way):** `picks::classify(wanted, found)` cleans the source's title (it takes known bracket words such as Volume, Novel, Official, a language, Colour out of it and keeps them as labels), then decides: the same title is an exact match; the same words with nothing added, or a letter-pair likeness of 0.8, is "Similar title". A different trailing number ("Doom Breaker 2"), or words added after a colon ("Solo Leveling: Ragnarok"), is not a match. The apps first search with the main title, and for a source with no match they try the first two other names. The colon rule is a rough guess and must be tested on real titles.

**Not done on purpose:** a "Continue chapter N" action (the title page has no series yet), a percent for match confidence, and tabs.

## Picks list screen redesign (2026-12-13)

The owner said the "People are talking about" screen also looks "really, really, really bad". Three research passes (Dribbble/Behance/Google, 18 real apps, Apple/Material/NN-g guidelines)
agree. Notes: scratchpad `research-picks-dribbble.md`, `research-picks-apps.md`, `research-picks-guidelines.md`. All sizes are estimates from screenshots, not measured in apps.

**What was wrong:** a two-line page title; four identical rows of identical 128 pt covers; three grey text lines under each cover; no hero, no rank, no reason why a title is here,
no source named, nothing that tells the four lists apart (the Behance case study "A home screen that earns the tap" names it: "Every row looked the same").

**Rules the three passes share:** one hero first; a different card shape per list; cover leads and text is small; section title 18 pt plus one grey line that says how the list is made;
rank numbers only in a list where order is the point; one badge per cover at most; one accent colour; glass only on controls (back button, pills), never on cards or on covers;
plain text for sources (`r/manhwa`, `Instagram`), no Reddit or Instagram logos (SF Symbols has none; brand and store rules point the same way; a risk reading, not legal advice);
no carousel dots, no auto-advance, no word "trending"; never any comment text or user name.

**The page, top to bottom (390 pt phone, side margin 16, content width 358):**
1. Header: glass back button 44 pt; title "People are talking about" on ONE line, bold 26 (shrinks a little if long); under it 13 pt grey `Updated {ago} · From Reddit and Instagram`. Offline: the offline line under that.
2. Kind pills: one row, 36 high, full radius, gap 8, the chosen one filled yellow (as now).
3. Four sections in file order. Each has a 18 pt bold title (from the file) and one 13 pt grey line by list id: `new` picksHintNew, `now` picksHintNow, `week` picksHintWeek, `gems` picksHintGems (unknown id: no line).
   - **new, hero carousel** (all titles of the list, swipe, paged, no auto-advance, no dots). Card as wide as the content, radius = card radius token, about 300 pt high (content decides). Back: the cover filled and blurred
     (radius about 28) under a dark scrim (about 40% to 60%). Left: the SHARP cover 132 x 198, radius thumb token. Right: a "New" chip (yellow, text dark) and the kind chip (white 20% fill, white text), then the title bold 22 white (3 lines max),
     then `78 · Ongoing · 2025` white 80%, then the `from` line white 70% with the small `chats` icon. Under both: the synopsis, 3 lines, 13 pt white 85% (none when missing). Top right: a counter chip `1 / 12` (only when more than one). The whole card is one tap target to the title page (zoom).
     Android below API 31 cannot blur: use the cover scaled up with a heavier scrim.
   - **now, wide cards** shelf: 280 x 124, card fill token, radius card token, padding 10, gap 12, about 1 1/3 cards visible. Cover 76 x 112 at left. Right: title 15 semibold (2 lines), `Manhwa · 2025` 12 grey, the `from` line 12 grey, then a small yellow dot and `N threads`.
   - **week, ranked list** in ONE card (radius card token, padding 12): top 5 rows, each about 92 high: a rank numeral (heavy, 28, one fixed 36 pt column), the cover 56 x 84 (radius = what AkiRow uses for thumbnails), title 16 semibold (2 lines), one grey 13 pt line (the synopsis cut to one line; hidden when missing),
     the `from` line and `N threads` 12 grey, and at the right the rating in a small soft-yellow pill (hidden when no rating). A hairline between rows. A text button `Show all 12` (dark text, chevron) opens the rest in place, `Show less` closes it (none when 5 or fewer). The order is the file order, which is the job's score order, so the rank is honest.
   - **gems, poster shelf**: posters 156 x 234, radius 24, the title in white bold 15 (2 lines) on a dark gradient at the bottom of the cover, the rating in a white chip with dark text at the top right (hidden when none). Under it one 12 pt grey line `Manhwa · 2 threads`. About 2 1/4 posters visible. No band behind the row.
4. Nothing else: no footer, no "See all" screens (every list has 12 titles at most, so each shelf shows all of them).

**One tap target per card; the zoom transition to the title page stays** (each card is a transition source with its own tag).

**States:**
- Loading: the skeleton shapes the app already has (one hero-sized block and two row blocks), heights reserved so nothing jumps; if the app has none for this, a spinner as now.
- Offline with a kept copy: the offline line shows; a list older than 3 days hides `now` (as now).
- The kind pill leaves a list empty: that section is hidden. All sections empty: `picksNothingForKind` with a `picksShowAllKinds` button.
- Short lists: one hero title shows without counter; five or fewer ranked rows show no "Show all"; shelves with few cards show no peek gap.
- Missing cover: placeholder. Missing rating: no chip. Missing summary: no synopsis line. Title 60 characters: cut with an ellipsis at the line limits above.
- Dynamic Type or large font: heights are minimums, text wraps, nothing is cut off, the numeral column and covers keep their size.

**Accessibility:** each card is one element: `{title}, {kind}, rated {n}, {count} threads, from {from}` (`picksOpenTitle` is the action hint); section titles are headings; the hero says `{n} of {total}`; ranked rows start with `Number {n}`; hit areas at least 44 pt (48 dp); text on the cover or the hero scrim has contrast 4.5 or better; Reduce Motion adds nothing (we add no motion of our own, the zoom stays).

**Shared parts done in the core (2026-12-13):** `PickView.from` (`r/manhwa · Instagram`, from `picks::from_line`); covers now come as the 460 px size (`/cover/large/`, the file holds 230 px: AniList names its sizes one step low); copy keys
`picksHintNew/Now/Week/Gems`, `picksFromWhere`, `picksCounter`, `picksShowAll`, `picksShowLess`, `picksNothingForKind`, `picksShowAllKinds`, `picksBadgeNew`, `picksOpenTitle`.

**Not done on purpose:** rank arrows (we keep no yesterday list), quotes from threads (we keep none), view counts, a "See all" screen, a pager dot row, a coloured band.
