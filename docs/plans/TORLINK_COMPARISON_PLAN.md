# Torlink comparison: what to take for our search

Date: 2026-11-29. Status: research and plan. No product code changed.

Torlink is `https://github.com/baairon/torlink`, a Node terminal app that searches torrent sites.
We cloned it to a temp folder and compared it with our Rust search in `crates/core`.
All live checks below ran from one Mac, on one day, so treat them as samples and not as proof.

## Short answer

Torlink is not better than us at finding things. It is smaller and simpler.

| Topic | Torlink | Akidev |
|---|---|---|
| Sources | 8, written in code | 29 indexer definitions in `crates/core/sources.json`, signed and updated without a release |
| Mirrors | YTS only (3 hosts) | Every indexer can have up to 8 hosts, hedged after 1 s, with a rest time per dead host that is saved on disk |
| Search terms | The text the user typed | Up to 8 forms per title variant (`S01E05`, `05`, `5`, `S01`, bare title), plus alias titles, plus IMDb and Kitsu ids |
| Relevance | Every typed word must be in the name | Title, year, season, episode, extras, country and pack checks in `releases.rs` |
| Health | Flag `reportsHealth` per source | Seeders are `null` when unknown, zero only when observed |
| Failures | Retry with backoff, then show "source offline" | Failure-aware cache, global request cap (24 at once), shared in-flight requests, report per source |
| Trackers | Merges every tracker from every source into the magnet | Keeps only trackers from our own list, on purpose (security) |

So the useful part is small: a few tricks that fix real holes. They are in the next section.

## What torlink does that we do not (checked)

### 1. The Pirate Bay answers differently for each URL form (real gap, measured)

Torlink knows that `apibay.org` caches each exact URL. A search can get a fake "No results returned"
row on one URL, while the same search on another URL works. So torlink retries with `&cat=0`
(`src/sources/piratebay.ts`, function `searchItems`).

Our `apibay` indexer sends only `q=<term>&cat=0`. We drop the fake row, so a poisoned URL gives zero rows.

We tested 20 popular titles on 2026-11-29 with three URL forms:

| URL form | Titles with results (of 20) |
|---|---|
| `cat=0` (ours today) | 12 |
| no `cat` | 6 |
| `cat=200` (all video) | 3 |
| Any of the three | 14 |

Two titles were found only by another form: "game of thrones" (only `cat=200`) and "oppenheimer"
(only no `cat`). Six titles gave nothing in any form. Those may be real gaps, or apibay may have
limited us because we sent 60 requests fast. So the honest gain is about 2 in 20 titles, noisy.

### 2. Torlink keeps only video rows from TPB

It keeps categories 201, 202, 207, 209 (movies) and 205, 208 (TV). We use `cat=0`, so non-video rows come in.
For "dune" we saw 6 of 100 rows that were audio, games or "other". Our title checks drop most of them
later, so the harm is small. It is a cheap clean-up, not a recall gain.

### 3. EZTV by IMDb id (possible gain, not verified)

EZTV has an API that takes only `imdb_id`, `limit` and `page` (`src/sources/eztv.ts`, long comment).
Torlink asks it by show id and gets the show's catalogue.

We use `rss.ftp.sh` for EZTV. That feed has only recent items, and the main one only 1080p x265.
So old episodes of a Western show can be missing from it. We have the IMDb id already, so we could ask
the EZTV API directly with `{imdb_digits}`. The engine has that hole already.

Limits: the API returns at most 100 rows, newest first, and our engine has no paging, so a show with
more than 100 torrents loses its oldest ones. And from this Mac `eztvx.to`, `eztv.wf`, `eztv.tf` and
`eztv.yt` all timed out, so we could not see an answer. It must be tested from the server box first.
Other series sources (Torrentio, TorrentsDB, Zilean, Knaben, TPB) may already cover most of this.

### 4. Retry-After and Cloudflare awareness (small)

`fetchResilient` in `src/util/net.ts` reads `Retry-After`, caps it at 20 s, and fails fast when a
503 comes from Cloudflare or DDoS-Guard. Our `ask_hosts` rests a failed host for a fixed
`cooldown_secs` (60 s by default) and never reads `Retry-After`. `error_for_status()` in
`crates/core/src/indexers/mod.rs` throws the headers away. Only the Prowlarr code (`fallback.rs`)
reads `Retry-After`. Gain: a rate-limited host rests the time it asked for, not a guess.

## What we should not copy

- **BitTorrented.** Torlink uses `bittorrented.com`. It now answers `401 "BitTorrented is invite only"`
  (checked). That source is dead for us.
- **Merging trackers from every source.** Torlink does this in `src/ui/dedupe.ts`. Our `safe_magnet`
  keeps only trackers from our signed list. That blocks hostile trackers, web seeds and passkeys.
  Keep ours.
- **YTS hosts `yts.mx`, `yts.am`, `yts.rs`.** `yts.mx` and `yts.am` did not answer here. `yts.rs`
  answers, but it returns zero movies for an IMDb query. Our engine takes the first mirror that
  answers, even with zero rows. So `yts.rs` as a mirror would win and hide good results.
- **FitGirl (games).** Not our product. It also has no seeder data.
- **Browse lists with an empty query** (YTS latest, TPB top 100). Our apps browse from catalogue
  providers, not from torrent sites.
- **WordPress RSS paging, token filter, sort cycle.** Our ranking is stricter.

## Plan

Each step is small and has a check. Do them in this order. Do not commit or deploy without a go-ahead.

### Step 1. Add two TPB fallback indexers (data only, no Rust change)

Add `apibay-video` (`cat=200`) and `apibay-plain` (no `cat`) to `crates/core/sources.json` and to the
`akidev-sources` repo. Mark both `"fallback": true` so they run only when the first indexers found
nothing playable. That keeps normal load the same.

Why this works with no code: each indexer id has its own cache key, so the three URL forms are
cached apart. The rest time is per host string, so one dead `apibay.org` rests all three together.

Done when:
- `cargo test -p akidev-core` passes, including a new test next to `apibay_reads_numbers_sent_as_text_and_its_no_results_row` in `indexers/extract.rs` for each new form.
- `indexers::check` accepts both definitions.
- A live search for "game of thrones" S01E05 shows rows from `apibay-video` in the `[search]` log line.

Rule from our notes: publish the sources document first, then deploy.

Option for later, only if we want fewer definitions: a code field on `RequestDef` that lists
alternate query forms to try when the answer has no rows. It is cleaner in the report, but it adds
engine code. Not needed now.

### Step 2. Make TPB video-only on the main form

Change the main `apibay` indexer to drop rows whose `category` does not start with `2`. The `drop`
conditions today can only test `equals`, `starts_with` or `differs`, so use `differs` on each
non-video first digit, or add the `cat=200` form from step 1 as the main one. Check first that this
does not lose rows: in our sample `cat=200` found fewer titles than `cat=0`. So prefer the drop rule.

Done when: the test fixture with a mixed-category answer keeps only the video rows.

### Step 3. Test EZTV from the server, then decide

On the Lightsail box run one request to each mirror:

```bash
curl -s -m 15 "https://eztvx.to/api/get-torrents?limit=3&imdb_id=0903747" | head -c 400
```

If it answers, add an `eztv-api` indexer: kind `series`, fanout `once`, path `/api/get-torrents`,
query `imdb_id={imdb_digits}` and `limit=100`, rows `torrents`, fields `title`, `hash`, `size_bytes`
and `seeds`. Compare "episodes found" with and without it on 20 older episodes of long shows.
If it does not answer from the server, drop this step.

### Step 4. Honor Retry-After (small Rust change)

In `ask` (`crates/core/src/indexers/mod.rs`), read the status and `Retry-After` before
`error_for_status()` throws them away. For 429 and 503, return a `RateLimited` outcome with the wait.
In `ask_hosts`, rest the host for the longer of `cooldown_secs` and that wait, capped at one hour.
Add a test with the same local test server the other indexer tests use.

Done when: a test shows a host that answers `429` with `Retry-After: 120` is not asked again for 120 s.

### Step 5. Measure

Before and after steps 1 to 3, run the same 30 titles (10 films, 10 series, 10 anime, with old and
new episodes) and record, from `SearchOutcome.sources` and the `[search]` log: releases found,
time to first playable release, and failures per indexer. Keep the table in this file.
Without this we cannot say the change helped.

## What we read

Torlink: all of `src/sources/`, `src/util/net.ts`, `src/ui/dedupe.ts`, `filter.ts`, `sort.ts`,
`src/ui/hooks/useConcurrentSearch.ts`, `src/cli/search.ts`, `src/config/trackers.ts`. We only skimmed
the download queue and engine, the TUI components, the daemon and the update code, because they do
not affect which results are found.

Akidev: `crates/core/src/indexers/mod.rs` (engine, planning, hedging, cache, admission),
`definition.rs`, `releases.rs` (ranking and term builders), `stream.rs` (search flow),
`apps/server/src/fallback.rs` (header and Retry-After handling), `cache.rs`, `crates/core/sources.json`,
and our earlier plans (`SOURCE_RELIABILITY_PLAN.md`, `TORRENTIAL_RESEARCH.md`, `DESKTOP_TORRENT_SEARCH_PLAN.md`).
We did not read `play.rs`, `debrid.rs`, `archive.rs`, the body of `extract.rs`, or the web, TV and desktop clients.
