# Plan: better picks from Instagram, Reddit and genres

Date: 2026-12-18. Status: Step 1 is built and tested on your Mac (branch `picks-justone` in `~/projects/manga-sources`, not committed, not pushed). Step 2 (the apps) is not started.
This extends `docs/plans/RECOMMENDATIONS_PLAN.md` (the daily job) and `docs/plans/PHONE_INSIGHTS_PLAN.md` (the survey and the funnel).

The daily job in `~/projects/manga-sources/recs/recs.mjs` reads Reddit and Instagram and writes `picks.json`.
Readers call it "good but not useful", and 6 of 9 finished surveys ask first for "Finding series".
This plan says why the job misses good posts, and how to fix it in two steps.

## Built and tested on 2026-12-18 (Step 1)

You chose: no Perigon at all, JustOne for Instagram and TikTok, Composio with your Reddit account for Reddit.
The job now does this (all in `recs/recs.mjs`, the places to search are in `recs/recs-sources.json`):
- **Reddit** (free): the top posts of the week of 6 subreddits, through your Composio account, one subreddit at a time with a pause.
  A post counts when it asks for or gives titles and has at least 12 comments. A subreddit that Reddit blocks (429) is searched through JustOne instead.
  The comments of the 20 biggest threads are read (free). In three runs Reddit blocked nothing. The 429 answers that I got before (six calls in a row, over 12 minutes) are not explained: I do not know if they came from my own burst of calls or from a limit on the shared connection. The job is built for both: it falls back to JustOne.
- **Instagram** (JustOne): 3 keyword searches and 2 hashtag pages a day, taken in turns from a longer list. Slides of carousels come with the search, so no extra call.
  A model (Haiku) reads the slides of up to 12 carousels (the pictures come with the search, so this costs no JustOne call). A model (Jev) chooses the 6 posts whose comments are read.
- **TikTok** (JustOne): 3 searches a day, most liked of the last week, and the comments of 4 posts.
- **Genres**: 2 genres a day. For each one: the best TikTok posts of the month, and the threads of r/manhwarecommendations about that genre (any age).
  The genre of a title comes from AniList, never from the search.
- **Dates**: a thread counts by the day it was written. A year-old carousel read today cannot enter "talked about this week". Old posts feed only the hidden gems and the genre rows, and are kept longer (60 days, and 90 days before they can be bought again).
- **Matching**: Korean and Chinese names now have a key, AniList's native name is used, and a few labels ("Name", "Title", "Status") are not titles. A work with no English title shows the AniList synonym that is nearest to the name that people wrote (never the text of a post). The tags that block a title are kept in full, in AniList's order, so none is cut before the check.
- **Files**: `picks.json` (the four lists, same shape as before, the live 1.12 apps read it), and the genres: `picks-genre-<id>.json` for each of 16 genres (up to 30 titles, signed, each in the shape of `picks.json` with one list) with an index `picks-genres.json` (schema 2). No app reads them yet. Built on the branch `genre-files` of `manga-sources` on 2026-12-18, not merged. App 1.13 must compare `lists[0].id` of a genre file with the genre it asked for.
- **Time and money**: matching titles is slow, because AniList answers 30 requests a minute. The job stops matching after 30 minutes (the workflow has 60 minutes in all). Items not yet read stay for the next day.
- **Old state**: every saved title in R2 is of the old kind. The job brings them up to date 50 at a time (762 titles took 16 requests and 34 seconds in a test), so the first run on GitHub does not wait for each title.

What the runs showed (one empty-state run, then a second run with the first state):

| | Old live file | Run 1 (53 of 83 items read) | Run 2 (all 63 items read) |
|---|---|---|---|
| Picks in four lists | 48 | 42 | 47 |
| Kinds | 47 manhwa, 1 manga, 0 manhua | 39 manhwa, 1 manga, 2 manhua | 44 manhwa, 2 manga, 1 manhua |
| First source of a pick | Reddit, Instagram, X | Reddit 36, Instagram 6 | Reddit 36, Instagram 9, TikTok 2 |
| Titles named / found on AniList | not counted | 993 / 834 (84%) | 394 / 334 (85%) |
| Titles written in the source text | not checked | 96% | 92% |
| Genre rows | none | 16 rows of 10 | 16 rows of 10 |
| JustOne calls (about 1.4 cents each) | 5 | 22 (about 31 cents) | 22 (about 31 cents) |
| OpenRouter cost | not measured | about 4.5 cents | about 2.2 cents |
| Run time | 10 to 16 minutes | 40 minutes (cut by the time limit) | 18 minutes |

- The real `picks.json` of run 2 passed the same check that the apps use (`picks::parse`: signature, schema 1, size, link rules). 47 picks, 2 of them have no link left, because the apps keep only Reddit and Instagram links. The Android and iOS code skip the "why" part when no link is left.
- The four lists are still mostly Action and Fantasy manhwa, because most people who write in r/manhwa ask for those. The genre rows are the answer to that.
- TikTok brings many BL and romance posts, but most of those titles are webtoons that AniList does not list. Of the 141 names that run 1 could not match: 126 are not on AniList (or are another work), 12 are on AniList and flagged adult (3 of them tagged Boys' Love), and 3 are on AniList and were missed. So the adult filter drops little (about 1% of the names). TikTok gave 9 of the 22 JustOne calls and 2 first-source picks in run 2. I did not exclude Boys' Love. This is your decision (see below).
- Blocked Reddit day, tested with a wrong Composio key: the job fell back to JustOne's Reddit search, found no thread that is recent enough, and went on with Instagram and TikTok only. A day like this gives few picks from Reddit.
- Edge cases tested: no token (stops with a clear error), a call limit of 1 (the other searches are skipped and the run still writes the files), and no new items (the lists are made from the state).
- Your 10 good links never came, so I could not trace where your best posts die. The new search gives more posts than before, but I have not proven that it finds what you see in your feed.

## Decisions for you after the build

1. Set the GitHub secret `JUSTONE_TOKEN` on `dishant0406/manga-sources`. The job stops with an error when it is missing. Delete the secret `PERIGON_API_KEY`, which nothing uses now. Rotate the JustOne token, the Composio key and the Perigon key, because they were written in chat.
2. Boys' Love: keep it in the lists, or add `"Boys' Love"` to `exclude_tags` in `recs/recs-sources.json`? Both stores list the apps.
3. Commit and push the branch, and run the workflow once with the `fresh` option off.
4. Step 2: the genre rows need app 1.13 (a genre filter row, the events in the map, and `first` instead of `first { }` on the Android card tap).

## Research that led to this (kept for reference; the Perigon parts are out of date)

## Urgent: the Perigon credits run out in about a week

The Perigon account has 418 credits left, no monthly allowance, and Perigon projects that they end on 2026-12-24.
A social search costs 3 credits. The job runs about 15 searches a day, so it uses about 45 credits a day.
When the credits end, every search fails, the job finds nothing new, and the lists empty out as old threads leave the state (7 days).
My probes today used about 117 credits of the 535 that were left. I did not check the balance first. I should have.
The balance check is free: Composio tool `PERIGON_MCP_GET_API_ACCESS`.
If Perigon only does Reddit (6 searches a day, 18 credits), the credits last until about 9 January.
With 3 searches a day (9 credits) they last until about the start of February. The monthly allowance is 0, so free credits do not renew.
Paid plans: Individual $25 a month for 2,000 credits (licence text says "personal use"), Launch $225 for 10,000 ("limited commercial use").
I did not read the licence terms at https://perigon.io/pricing.md. Please read them before you pay.

## What I measured (2026-12-18, read-only)

About 37 Perigon searches (about 117 credits) and 5 JustOne calls (about 6 cents). I also read the live `picks.json`, PostHog and the app code.
The samples are small, so treat every number as a hint.

Live `picks.json` (48 picks, made 2026-12-17):
- 47 manhwa, 1 manga, 0 manhua.
- Action is on 35 picks and Fantasy on 34. Romance is on 5, Comedy on 4. Horror, Sports and Slice of Life are on 1 each.
- Source links: Reddit 93, Instagram 21, X 9.

Picks screen, 30 days (PostHog): 21 people opened it, 8 opened a pick, 5 started reading from one, 2 opened a source link.
9 of the 21 used the kind filter. In the last 7 days about 146 people opened the app on 1.12.
The picks icon shows only to people who added Akidev's source list, and I do not know that share.
So I cannot say what part of the readers see the screen.

## Why the job misses good posts

Proven by a probe, unless it says "inferred".

### Reddit
1. The job asks `q=*`, `TOP`, `WEEK` in each subreddit. In r/manhwa that gave 25 posts: 8 memes, 5 pictures, 6 discussions, 1 rant,
   2 questions, 2 news and 1 recommendation. In r/manga it gave chapter links (`[DISC] ...`) with 14 to 138 comments.
2. The same call with `q=recommend` gave this week's request threads. In r/manhwa: 25 threads, age 1 to 7 days, 8 with 15 or more
   comments. In r/manhwarecommendations (`q=*`): 18 with 15 or more comments, for example "Tell Me Your Peak" (241), "Found a new Gem" (84).
   In r/MangaRecommendations: 10. So the best fix is only a change of the query in the map, with the same 3 credits for each call.
3. `sort=COMMENTS` is a trap. It ignores `time`. The median age was 465 days in r/manhwarecommendations and 785 days in r/manhwa.
   `sort=NEW` is fresh, but a thread has 0 to 12 comments on day 0, so it is too early.
4. r/manhua is thin. The best query gave 11 threads and none had 15 comments. This is why no manhua pick reaches the lists.
5. The job reads the comments of only 8 Reddit threads a day (`comments.reddit`). The others are read from the post text alone.
6. The extractor counts "ask for more like it" as a recommendation (`SYSTEM` in `recs.mjs`). A post that asks for "games like Pick Me Up"
   votes for Pick Me Up. Inferred from the code. I did not check `names.json`. It probably lifts the famous seed titles.

### Instagram
1. The job asks for the newest 25 posts of one phrase. In 30 days that phrase has 41 posts in Perigon, and 18 of the first 25 come
   from one account (`@manhwaink`, one caption template). Only 8 of 25 passed the job's own filters.
2. A real reel (`@jusdrain`, 29,420 likes, 402,911 views) was in the pool. The job does not pass `sort`, so it never ranks by likes or views.
   Perigon also takes `limit` up to 100, `offset`, `handles` (a creator list) and `language`. The job uses none of them.
3. Wide searches do not fix the pool. Four words in one call matched random speech and on-screen text: 8 of 100 posts passed `isComic`.
   Twenty exact recommendation phrases, in the caption and hashtags only, gave just 8 posts in 30 days (7 accounts).
   Four recommendation hashtags gave 9 posts. So Perigon's Instagram pool for recommendations is about 25 to 40 posts a month. Inferred:
   it looks like a sample of Instagram, and I cannot see Instagram itself.
4. JustOne's hashtag page (`JUST_ONE_API_INSTAGRAM_SEARCH_HASHTAG_POSTS`, 1.4 cents a page, 15 posts) is much closer to what you
   see on Instagram. #manhwarecommendations had posts with 2,000 to 174,000 likes. But it is "top posts", so it is evergreen: the median
   age was 107 to 149 days, and only 2 to 3 posts on each page were under 30 days old. It is a source for gems and genres, not for "now".
   The first version of the job used JustOne hashtags, and you said they worked.
5. JustOne's reels search gave 5 reels per call, and only 1 of 5 was under 45 days old.
6. Many recommendation posts are carousels that name titles on the slides. The job reads slides for only 6 posts a day.

### Genres
1. A genre word in Perigon gives news posts ("END Series", "NEW MANHWA"). "horror manhwa" gave 2 posts.
2. Reddit works when the search stays inside the comic subreddits: `q=comedy` in r/manhwarecommendations gave threads with 123 to 249
   comments. A search of all Reddit gave megathreads about movies and games, so never search all of Reddit by genre.
3. I could not count the titles of each genre in the job's saved state. The state is in R2 (`state/recs.json`) and I have no key.
   A local run is needed first.
4. The genre must come from AniList data of the matched title, never from the query or from model text. AniList has 19 genres.
   Without Hentai, Ecchi, Mahou Shoujo, Mecha and Music, 14 remain: Action, Adventure, Comedy, Drama, Fantasy, Horror, Mystery,
   Psychological, Romance, Sci-Fi, Slice of Life, Sports, Supernatural, Thriller. Isekai and Martial Arts are AniList tags, not genres.
   The apps already have a genre filter for browsing a source (`FiltersSheet.kt`, found by grep, not read). The picks screen has only a kind filter.

### Korean titles never match
`normal()` keeps only a to z and 0 to 9. A Hangul name becomes an empty key, and `match` returns nothing for it. I tested
`망나니악녀가돌아왔다`: the key is empty. AniList does find a Korean native name (`악녀는 아가님을 지켜요` found the right series),
but `FIELDS` does not ask for the native title. Many new romance posts name only the Korean title.

## JustOne tests (2026-12-18, 4 calls, ¥0.40)

JustOne prices (from your dashboard): ¥0.10 a call for every Instagram, Reddit and TikTok endpoint you sent, ¥0.05 for TikTok trending hashtags.
At about 7.1 yuan to the dollar that is about 1.4 cents a call. I used your token in commands only and did not save it.
- **TikTok `search-post`** (`sortType=MOST_LIKED`, `publishTime=ONE_WEEK`): 20 posts, all 3 to 7 days old, with 32,000 to 231,000 likes
  and 150,000 to 640,000 views. This is the only "what is hot this week" source that I found. Titles sit in the caption or hashtags
  (for example "mr a's farm on lezhin"). The top posts are mostly BL and romance manhwa, which fits your feed and not our Action and Fantasy lists.
  It pages by `offset` in steps of 20. It also has `region` and `sortType`.
- **Instagram `general-search`** (the real Instagram search): 10 posts a call, with a next-page token. Results are evergreen: ages 5 to 335
  days, with likes from 0 to 53,000. Many are carousels that list titles ("Best manhwas that I read in 2025"). No date filter.
- **Instagram hashtag pages**: 15 posts a call, evergreen too (see above).
- **Reddit `search`**: weak. It has only `keyword` and `after`, with no sort, time or subreddit field. It returned 7 posts a call in relevance
  order, from 4 days to 749 days old. `subreddit:manhwa recommend` in the keyword does work to stay inside one subreddit. It cannot replace Perigon's "top this week".
- **Reddit through Composio's own Reddit tools** (`REDDIT_RETRIEVE_REDDIT_POST`, free, with `sort=top`, `time_filter=week`, up to 100 posts a call):
  all calls returned HTTP 429 (Reddit rate limit), also one single call. The job already waits and retries on 429. It is not reliable for listings today.

## Limits of the live apps (blocking for the genre rows)

Read in code, not run:
- **Android 1.12 crashes on a new list id.** `PicksScreen.kt` does `AnalyticsPickList.entries.first { it.value == list.id }` when a card
  is tapped. It knows `new`, `now`, `week` and `gems`. Any other id throws on the tap. iOS 1.12 draws an unknown id as a shelf.
- The apps accept `schema` 1 only, and the file at most 256 KB (`MAX_FILE` in `crates/manga/src/picks.rs`). The live file is 62 KB for 48
  picks, so 16 genres of 10 picks would be about 200 KB. Too close to the limit.
- Unknown fields in a pick are ignored. The apps show only 4 tags.
So genre rows need a second signed file and a new app version. They cannot go into `picks.json` while 1.12 is in use.

## The plan

### Step 0: before any change
- Credits: decide how to pay for the searches (see the decision below). This is the deadline.
- Send about 10 links that you call really good. I trace each one through the job and note where it dies. This gates the Instagram
  choices only. The Reddit faults are already proven.
- One local `--verbose` run as a baseline, with a count of the loss at each stage and the real cost. I do not know the cost of a run today.
  The figure of 4.70 USD that I quoted earlier was the key's usage, not one run. I need your OK on a cap first.

### Step 1: job only, no app release (improves the 4 lists now)
Reddit (no extra credits). Preferred, your idea: list with your connected Reddit account in Composio, and use Perigon only as the fallback:
- `REDDIT_RETRIEVE_REDDIT_POST` (`sort=top`, `time_filter=week`, `max_results=100`) gives up to 100 posts a call at no paid cost. It has no keyword
  search, so the job filters by flair, request words in the title and comment count itself. Today (2026-12-18) I tried it 3 times over 12 minutes:
  every call returned 429, and so did a comments call. In the last 3 daily runs the comment reads worked (10, 9 and 10 threads read, 1 rate-limit
  failure). So low volume works, but I did not prove a listing. Space the calls, retry with a wait, and fall back to Perigon when a 429 stays.
  The Perigon version of the same fix, if the fallback is used:
- In `recs-sources.json`, set `q=recommend` for r/manhwa, r/webtoons, r/manga and r/manhua, and keep `q=*` for the two recommendation
  subreddits. Keep `TOP` and `WEEK`. Keep only threads with 15 or more comments and a request flair or a request word in the title.
- Read the comments of about 20 threads a day, not 8. They go through your connected Reddit account, so they cost no paid call.
  On a rate limit (429) the job already waits and retries. The fallback is `JUST_ONE_API_REDDIT_GET_POST_COMMENTS` (paid, cents).
- A title in the post itself counts as `mixed`, not `recommend`. Only a comment can recommend.
- Add the weekly "what are you reading" threads of r/manga (300 or more comments, a new thread every week).
- The workflow has `timeout-minutes: 30`. A normal run takes 10 to 16 minutes and the fresh run on 2026-12-13 took 25. More comment
  reads can pass 30, and a timeout publishes nothing. Raise the limit to 45 and watch the run time.

Instagram (JustOne, no Perigon):
- `general-search` with 3 keywords a day and hashtag pages for 3 hashtags a day, 1 page each. Read each post once (the state has a dedupe).
  They are evergreen, so use them for gems and genres. Filter by `taken_at` for the "new" list.
- Read slides for more carousels.
- Drop Instagram from Perigon (small pool, 3 credits a search) and drop X (6 credits a day for 9 source links).

TikTok (JustOne): 3 searches a day with `MOST_LIKED` and `ONE_WEEK`, for example "manhwa recommendations", "manhua recommendations" and a
genre word. Titles come from the caption and hashtags, and the job can read comments (`get-post-comment`, ¥0.10) for the best few.
The apps drop a source link that is not Reddit or Instagram, so TikTok raises a score and shows no link. Not tested.

Matching:
- Ask AniList for `title.native`. When `normal(name)` is empty, search with the Hangul string and accept a title whose native name is equal.

Genres (still inside the four lists):
- Count the titles of each genre in the state after the baseline run. If a genre is thin, run Reddit genre searches inside the comic subreddits.
- Rotate 4 genres a day. `MAX_SEARCHES` is 30. With 3 credits a search, every extra search needs credits.
- Add manhua. The manhua quota is still undecided.

Cost of Step 1, per day: Reddit on Perigon, 3 request-heavy subreddits (9 credits, free credits until about the start of February);
JustOne 3 TikTok searches, 3 Instagram searches and 3 hashtag pages (¥0.90, about 13 cents, about 4 dollars a month).
The comment and slide reads are extra and I have not measured them.
If Reddit moved to JustOne, the total would be about 6 dollars a month, but its search cannot sort by top this week, so it finds old threads.

### Step 2: needs app 1.13 and a second file
- A second signed file, for example `picks-genres.json`, with one list for each genre. The apps that do not know it never fetch it.
- A genre filter row on the picks screen. Every new screen or action needs its event in `content/analytics/events.json` first.
- Change `first` to `firstOrNull` in the Android list tap, and add the new list values to `pick_list` in the map. Both are required,
  because the genre lists use the same tap code.

## Not verified
- Whether Perigon holds the posts that you see on Instagram. Your links answer this.
- Whether the "seed title" vote lifts famous titles. Needs `names.json` from a verbose run.
- Whether the apps drop TikTok links (the code says Reddit or Instagram only).
- How many titles each genre has in the state.
- The cost of the new daily run, and its run time.
- The "Finding series" answer may mean search inside the app and not picks.
- JustOne's Reddit and TikTok searches. I did not test them. Perigon's Reddit sort and time controls are the part that I proved.

## Decisions for you
1. Credits: do not buy Perigon. Reddit goes through your Composio account, with Perigon free credits as the fallback. Do not buy Perigon yet. Move Instagram and add TikTok on JustOne now (about 4 dollars a month). Keep Perigon only for Reddit
   on the free credits, and decide on the $25 plan in January, after the licence check.
2. Send about 10 good links.
3. OK for one baseline run with a spend cap.
4. Confirm the genre list (14 AniList genres plus Isekai and Martial Arts), or change it.
5. Should the genre rows wait for app 1.13?
