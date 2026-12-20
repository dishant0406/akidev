# Web player plan

Written 2026-12-20. Status: web-side Phase 1 and the subtitle parts of Phase 2 are built (see `docs/design.md`, "The web player: speed, subtitle timing and the rest"). Server work (audio tracks, in-file subtitles, ASS, chapters, quality) is not started. Goal: a person opens our web player and finds what they need, and it starts fast.

**Scope: the web player only** (`apps/web`, plus the server work it needs). The desktop app plays with mpv and already has speed, subtitle menus and the rest (`apps/desktop/src/player.rs`, `docs/design.md:1169`). Treat the desktop player as the parity list: where it has a feature and the web does not, the web is the one behind.

## 0. Baseline, measured (PostHog, last 30 days)

From the `playback_ended` event (`first_frame_ms`, `stall_count`, `stall_ms`). **The sample is tiny and not test-filtered** (34 web events in 30 days, mostly the owner's own use), so read it as a hint, not a result.

| Stream | Outcome | Plays | Median first frame | Slowest 1 in 10 | Stalls per play |
| --- | --- | --- | --- | --- | --- |
| HLS | left | 19 | 4.8 s | 14.8 s | 0.63 (1.2 s each on average) |
| file | left | 5 | 3.9 s | 21.2 s | 0 |
| HLS | failed | 2 | 35 s | 58.7 s | 2.5 (14.6 s total) |

So HLS starts about a second slower than a plain file at the median, and the tail is long for both. The failures start slowest and stall most. This is the number every speed change below must beat. Before changing anything, get a bigger sample (a few days with the web events filtered to real users).

## 1. What we have today

The player is `apps/web/src/components/player.tsx` (864 lines). The watch page is `apps/web/src/app/watch/[key]/[id]/page.tsx`. The server side of HLS is `apps/server/src/hls.rs` and `media.rs`.

**Picture and stream.**
- A file the browser can play is set as `video.src` (range requests). Anything else becomes HLS: fragmented MP4 segments of 6 seconds, made by ffmpeg while the viewer watches. hls.js is loaded only for that case.
- The server copies video when it can, and re-encodes to H.264 capped at 720p when it must (CRF 22, veryfast). It maps **one video and the first audio track only** (`-map 0:v:0 -map 0:a:0?`). No embedded subtitles are served.
- **Which files get which treatment** (`decide()` in `apps/server/src/media.rs`). *Direct* (no conversion): MP4 with 8-bit H.264 and AAC or MP3 audio. *HLS, video copied* (source quality kept): 8-bit H.264 in any other container (MKV), and HEVC when the browser says it plays HEVC (`canPlayHevc`). *HLS, re-encoded to 720p*: everything else. That means **10-bit H.264 ("High 10", very common in anime fansubs), HEVC on a browser without HEVC (Firefox, most Chrome installs without hardware support), AV1 and 4:2:2 or 4:4:4 video all play at 720p at most.** Audio: AAC is copied as it is, every other codec (AC3, E-AC3, DTS, FLAC, Opus) becomes stereo AAC at 160 kbps, so surround is lost.
- hls.js has only two settings: `maxBufferLength: 30` and `startPosition: 0`. There is one quality level, so ABR does nothing.

**Controls.** Play/pause, back and forward 10 s, seek bar with buffered part, volume, mute, fullscreen, captions panel, sources panel, episodes panel, next episode (offered 40 s before the end), subtitle timing with `z` and `x`, resume position, watch party sync, playback telemetry.

**Keys.** space/k, arrows (±10 s, volume), m, f, z, x, Escape.

**Subtitles.** Only online files (OpenSubtitles and plugin sources), turned into WebVTT by the server and shown by the browser's own `<track>` renderer. The viewer can shift them by 0.1 s steps.

## 2. What is missing (the gaps)

Checked against the code, not guessed.

1. **No playback speed.** Not in the buttons, not in the keys. Every other player has it.
2. **No audio track choice.** Dual-audio releases (anime) always play track one. The server drops the others.
3. **No subtitles from inside the file.** The file's own subtitles are timed to that exact cut. We only offer online files, which are the ones that drift.
4. **Subtitle timing is only a constant shift.** It cannot fix a subtitle that drifts (25 fps file against a 23.976 fps video).
5. **No subtitle looks.** No size, colour, background or position. ASS/SSA styling (fonts, positions, karaoke) is lost.
6. **No picture-in-picture, no Media Session** (no lock-screen or headphone-key controls, no PiP buttons), no AirPlay or Cast.
7. **iPhone fullscreen does nothing.** The code comment says so: `requestFullscreen` on a `div` is refused on iPhone Safari and the error is swallowed.
8. **Touch is weak.** No double-tap to seek, no hold for 2x, no swipe for volume or brightness.
9. **Seek bar.** No time under the pointer, no thumbnail, no chapters, step is 1 s, the hidden range input says seconds to a screen reader.
10. **Keys.** No `j`/`l`, no `0-9` jump, no `,` `.` frame step, no `<` `>` speed, no `c` captions, no `Home`/`End`.
11. **Volume and speed are not remembered.**
12. **No skip intro, no chapters, no "stats for nerds".**
13. **Each `timeupdate` re-renders the whole 864-line component** (about 4 times a second), panels included.

## 3. What the research says

### Reddit (read through the Reddit connector, 2026-12-20)

Reddit web search is blocked for our search tool, so I read threads directly. The evidence is thin but it points one way.

- r/Piracy, ["Why does most streaming website have fucked up subtitles now?"](https://www.reddit.com/r/Piracy/comments/1xnnhdt/why_does_most_streaming_website_have_fucked_up/): people say the subtitle "stretched very unevenly", ended "about -600 secs" off, and slides "by like 20 seconds" in a 20-minute episode. Top reason given: sites grab the first subtitle they find without checking it.
- r/PiracyBackup, ["Streaming sites with subtitles that are actually timed correctly / with an offset option that works?"](https://www.reddit.com/r/PiracyBackup/comments/1xo6chs/streaming_sites_with_subtitles_that_are_actually/): "the offset option... doesn't work at all". The best answers were "stream it to vlc and feed in your own subs" and Stremio, because of "instant switch between different versions".
- r/StremioAddons, ["Subtitle Sync"](https://www.reddit.com/r/StremioAddons/comments/1yicnwd/subtitle_sync_subtitles_aligned_to_your_exact/) (161 points, 104 comments, 7,000 installs): the author says the delay button "does nothing when the subtitle was made for a different cut, or runs at a different speed. A 25 fps subtitle on a 23.976 fps file is about 2.5 minutes off after an hour". People praise it for fixing timing, and for AI translation when no subtitle exists in their language.
- r/chromeos, ["failing to find a video player"](https://www.reddit.com/r/chromeos/comments/1xuksbn/im_failing_to_find_a_video_player_for_my_uses_so/): wants MKV with "complex" subtitles in varying fonts, several audio tracks, several subtitle tracks, and a player that does not stop when it loses focus.
- r/VLC, ["I'm rebuilding VLC"](https://www.reddit.com/r/VLC/comments/1xqri9e/im_rebuilding_vlc_tell_me_everything_you_wish/): a small wishlist: save settings per video (image and audio sync), load an external audio track and sync it, 360 video. Weak signal.
- r/Stremio, [paid-features thread](https://www.reddit.com/r/Stremio/comments/1u226zm/some_of_you_act_like_stremio_betrayed_you_and_i/) (1,099 points): the anger is about basic quality-of-life features put behind a subscription. Lesson: keep the basics free.

- r/VLC, ["Took me years to realise my subtitles weren't late, they were drifting"](https://www.reddit.com/r/VLC/comments/1ym3vne/): the delay slider only fixes a constant offset. The fix people give is a **two-point sync** (pick one line near the start and one near the end, the tool works out shift and stretch). Another commenter says every subtitle editor has had this since the 2000s, so it is expected, not exotic.
- r/jellyfin, ["Subtitles out of sync? My subtitle sync tool beat ffsubsync..."](https://www.reddit.com/r/jellyfin/comments/1y9kbfk/): tools that re-time a subtitle by listening to the film exist (ffsubsync, alass, a new one called suba). Offsets of "minutes, not seconds" happen when a release has a different intro or recap. Confirms that server-side auto-sync is a real option later, and that it is a separate tool, not a player feature.
- r/animepiracy, [Ani3Lix](https://www.reddit.com/r/animepiracy/comments/1ykhwr9/) (a web player, our direct competitor in shape): AniSkip auto-skip for openings and endings, next-episode preloading at 85%, WebVTT plus .ass/.ssa subtitles with font styling and a ±0.5 s offset, double-tap seek, swipe for brightness and volume, hold for 2x. This is the feature bar that anime web players ship now. **This also confirms AniSkip exists as a working skip-timestamp source.**
- r/Piracy, ["Streaming Sites"](https://www.reddit.com/r/Piracy/comments/1rjielf/) (131 comments) and [a speed complaint thread](https://www.reddit.com/r/Piracy/comments/1x4wi60/): "slow loading and lag", "let it buffer for 20 minutes, and it somehow only plays 5 minutes before buffering again". Speed and stability are the first thing people judge a site by. Same thread family says: most sites share the same few upstream APIs, so the player and the source quality are where a site can stand out.
- r/jellyfin, ["Direct-Play everything in the browser with WebGPU"](https://www.reddit.com/r/jellyfin/comments/1wwa2ax/) (598 points): people want browsers to play any codec without a server conversion. It is one person's fork with ~30,000 changed lines, so it is a signal of demand, not something to copy. Our equivalent is the 720p re-encode cap in section 1.
- r/InternetPiracy, ["best streaming site has 4k and no ads and good ui"](https://www.reddit.com/r/InternetPiracy/comments/1xxn6y7/): the top comments are about forced sign-in and paid 4K, not about the player.

**Reading of it:** the loudest pain is subtitle timing and subtitle quality, then speed and stability of start, then multiple audio tracks and styled subtitles, then fast version switching (we already have a sources panel). The "extras" (skip intro, double-tap, hold for 2x) show up in competing anime players, not in complaints. I found no Reddit thread asking for thumbnails or an equalizer.

### VLC and mpv (the reference for "everything it needs")

From the [VLC pages](https://wiki.videolan.org/Documentation:Advanced_Use_of_VLC) and guides found: subtitle delay and audio delay in 50 ms steps, 10-band equalizer, A-B loop, speed presets, audio and subtitle track menus, playlists, loop and shuffle. Frame step and bookmarks I could not confirm from these sources, but both exist in VLC and mpv from my own knowledge (mark as unverified here). For the web, the ones that make sense are: speed, audio track, subtitle track and delay, A-B loop, frame step, aspect ratio, "stats", remembering settings per title. An equalizer and filters are desktop-app things and I would not build them for the web.

### Streaming apps (Jellyfin, Plex, YouTube, Netflix)

- Jellyfin 10.10 added server-side [media segments](https://forum.jellyfin.org/t-media-segments?page=1): the web client shows a skip button for intro and outro. Hover thumbnails ("trickplay") also work in its web player. Users report skip buttons missing on some clients, so reliability of the data matters more than the button.
- Everyone has: speed, captions menu with styling, quality menu, PiP, hover time on the seek bar, double-tap seek on mobile, autoplay next with a countdown you can cancel.

### Tools we could use

- **ASS rendering in the browser:** [JASSUB](https://github.com/ThaUnknown/jassub) (libass compiled to WebAssembly) renders SSA/ASS with fonts, including embedded ones. It needs OffscreenCanvas and WASM threads (Chrome, Safari, Firefox 105+).
- **Media Session API:** `seekto`, `nexttrack`, `previoustrack` handlers give lock-screen and PiP controls. From Chrome 142, a page that registers a media session handler can [enter PiP automatically](https://developer.chrome.com/blog/automatic-picture-in-picture-initiated-by-the-browser). Source: [web.dev](https://web.dev/articles/media-session).
- **`preservesPitch`:** keeps the voice natural at 1.5x. Works in current Chrome, Firefox, Safari ([MDN](https://developer.mozilla.org/docs/Web/API/HTMLMediaElement/preservesPitch)).
- **hls.js tuning:** `backBufferLength` defaults to Infinity, so played video is not freed. A short value (Mux suggests about 60 s) cuts memory ([hls.js API](https://hlsjs.video-dev.org/api-docs/)). `capLevelToPlayerSize` and `abrEwmaDefaultEstimate` only matter with several quality levels. We have one.
- **Player libraries:** [Video.js 10](https://www.mux.com/blog/video-js-v10-beta-hello-world-again) (stable since 2026, a rebuild by the people behind Plyr, Vidstack, Media Chrome and Mux Player) is the live option. Vidstack and Plyr now feed into it. Reddit gave me no real opinions on libraries, so this rests on blog posts only.

## 4. Decision: keep our own player

Do **not** swap to Video.js or Vidstack. Reasons: our player already has the watch party sync, the telemetry, the panels in our design language, resume, and the source switcher. A library would need all of that rebuilt on top of it. Everything missing above is small to add to what we have. We take patterns from the libraries, not the code.

One cleanup that pays for itself: split `player.tsx` so the time and seek bar re-render alone (gap 13), and move keys into a small table. The file is already large, and the next ten features would make it worse.

## 5. Plan, in order

Each phase ends with its analytics events (see section 7) and a test or a measured number.

### Phase 0: firm up the baseline (half a day)
- A first read is in section 0 above. It is a tiny sample. Collect more (the events are already sent), filter out the owner's own plays, and split by browser.
- Add one more timestamp to the existing telemetry so we can tell the page from the server: time from "play pressed" to "source found", then to "first segment loaded", then to "first frame". Today only the last one is recorded.

### Phase 1: quick wins, web only (about 2 days)
1. Speed menu (0.5x to 2x, `<` `>` keys, `preservesPitch` on), remembered. **Watch party:** the party already drives `playbackRate` to close small gaps (`player-party.ts:174` sets `element.playbackRate = change.speed`, and line 197 resets it to 1). A viewer's speed would fight that. Rule: in a party, only the host can pick a speed, the party protocol carries it, and the drift correction stays a small nudge on top of it. Outside a party, the viewer owns it. Write this rule into `design.md` with the change.
2. Keys: `j`/`l`, `0-9`, `,` `.` frame step (when paused), `c`, `Home`/`End`, `i` for PiP, `<` `>`. Add a "keyboard shortcuts" panel on `?`.
3. Remember volume and mute.
4. Picture-in-picture button and Media Session (play, pause, seekto, next).
5. iPhone fullscreen: fall back to `video.webkitEnterFullscreen()`.
6. Seek bar: time label under the pointer, `aria-valuetext`, finer step.
7. Touch: double-tap left or right to seek 10 s, with the ripple and the "+10s" label we already show.
8. Start `import("hls.js")` as soon as the watch page opens, while the source is still being found. It costs nothing and removes the chunk download from the start path.
9. hls.js: set `backBufferLength: 60`. Leave the rest.
10. Split the render so `timeupdate` does not re-render the panels.

### Phase 2: subtitles that are right (about 1 week). This is the biggest user pain.
1. **Subtitles from inside the file. Do a feasibility check first.** The API once served them: `apps/server/API.md` still shows `sub/0.vtt` (lines 122 and 234) and says `subtitles` is "always empty now" (line 138). Commit `5ab096d` ("subtitles from online providers", 2026-10-15) switched to online ones, and **no document records why in-file ones were dropped**. My guess, not a fact: a torrent's file is sparse and ffmpeg reads it from stdin in order, and subtitle cues are spread over the whole MKV, so a full extract has to wait for the whole file. A `Direct` MP4 also has no ffmpeg session. Test with a real MKV: how long until the track is complete, and does the viewer ever have to wait for it? Options if it is slow: extract only while the conversion is already reading the file, serve the cues as they are found (a growing VTT), or skip it. The same limit applies to audio renditions and ASS fonts in phase 3. Image subtitles (PGS) are out of scope, we say "not supported" in the list.
2. **Timing tools.** Keep `z`/`x`, add a slider with typed value, and a **speed fix**: presets 23.976→25 and 25→23.976 (and 24↔25), plus a free "stretch" factor. The main tool is a **two-point sync**: pause on a spoken line near the start, pick the cue, then do the same near the end, and the player works out shift and stretch (`new = (t - old1) * (new2 - new1) / (old2 - old1) + new1`). This is what Reddit users asked for. It is pure maths on cue times, so it is easy to unit test. Remember the result per title.
3. **Looks:** size, colour, background box, vertical position, saved. On desktop browsers, render the cues ourselves in a DOM layer so they look the same everywhere and in our fullscreen. **Conflict to settle:** a DOM layer (and a JASSUB canvas) is not shown by iPhone's native fullscreen (`webkitEnterFullscreen`, Phase 1 item 5) or by video picture-in-picture. Decision: on iPhone and in PiP, fall back to the browser's own `<track>` (WebVTT only, no styling, no ASS). Desktop gets the full layer. Say so in the captions panel when ASS is chosen on iPhone.
4. **Auto-pick the best subtitle:** we already rank by release name. Add a check against the in-file subtitle: if a cue's text and timing differ a lot at three places, show a small "may be out of sync" hint.
5. (Later, needs a decision) Server-side auto-sync, like ffsubsync. It is a CPU job per file, so it needs a budget. Not in this phase.

### Phase 3: audio tracks and styled subtitles (about 1 to 2 weeks, needs server work)
1. **Audio tracks.** ffmpeg writes separate audio renditions and `index.m3u8` becomes a master playlist with `#EXT-X-MEDIA` audio groups. hls.js then exposes `audioTracks`. The panel shows "Audio" with language and channel layout. For a plain file (`Direct`), browsers have no standard audio track API outside Safari, so a multi-audio file takes the HLS path. Cost: more ffmpeg output per session, so test the effect on the small server first (`ENCODE_AHEAD`, disk).
2. **ASS/SSA with JASSUB.** Serve the raw ASS plus the MKV's attached fonts. Load JASSUB only when an ASS track is chosen (like hls.js now). Big win for fansub anime, which is a core use here. Test on Safari and Firefox.
3. Per-title memory of audio and subtitle choice.

### Phase 4: navigation extras (as time allows)
- Chapters from the file (ffprobe gives them for free): marks on the seek bar and a list.
- Skip intro and outro. Needs timestamps. Chapters named "Opening" and "Ending" are the cheap source. For anime, AniSkip is a community timestamp source that competing web players use (confirmed by the Ani3Lix thread, section 3). I have **not** checked its API or whether we hold the ids it needs (it is keyed by MyAnimeList id and episode number, from my memory, unverified). Check before promising it.
- Hover thumbnails (trickplay): only for files already fully present, because a torrent file is sparse. Low value for the cost. Probably skip.
- "Stats" overlay (`i` or a menu): codec, resolution, bitrate, dropped frames (`getVideoPlaybackQuality`), buffer, stream type. Helps support and our own debugging. It must stay local, nothing extra is sent.
- A-B loop.
- Autoplay-next countdown with a cancel button and a setting.

### Speed track (runs beside the phases)
The player code is not the slow part for HLS. The slow part is: find a source, wait for the torrent bytes, wait for ffmpeg, wait for a 6 s segment. Things to test, each one measured against Phase 0:
- Shorter first segments: `-hls_init_time 2` so the first picture does not wait for 6 s of video. **Unverified for fmp4 with copied video** (a copy can only cut at the source's own keyframes). Needs a test.
- Warm the next episode's source while the viewer watches the last minutes.
- **Quality.** 720p is the ceiling for 10-bit H.264, HEVC on browsers without HEVC, AV1 and anything else that must be re-encoded (section 1). Options, each a server CPU cost to measure on the real box: raise the cap to 1080p for short sessions, use hardware encode if the server has it, keep surround by copying AC3 or E-AC3 audio when the browser plays it (Safari does; Chrome mostly does not), or tell the viewer plainly in the player that this copy is shown at 720p and that the desktop app plays the original. The last one costs nothing and fits the existing desktop push.
- First-frame work in the page: show the poster and the title at once and keep the spinner honest ("Finding source", "Converting").

## 6. Risks and open questions

- **Watch party:** speed, audio track and subtitle shift change what each person sees. Decide which are personal (subtitle looks, shift, subtitle language) and which the host controls (speed, seek, play). The party code is in `player-party.ts` and `lib/party/sync.ts`.
- **Server cost:** extra audio renditions and subtitle extraction cost CPU and disk on a small box. Run the existing e2e tests in `apps/server/src/e2e.rs` and measure.
- **Safari:** audio tracks, `webkitEnterFullscreen`, JASSUB need a real iPhone check. I cannot test an iPhone here without the simulator, and the web player in iOS Safari is not the same as the iOS app.
- **Privacy:** `apps/web/src/app/privacy/page.tsx` lists what streaming apps may send: pages, title ids, playback result and speed, subtitle language, update and error reports. Audio language is new and must be added to the policy first. Speed is already allowed. Nothing about what the subtitles say may be sent.
- **Reddit evidence is thin.** It supports the subtitle work strongly. For the rest (PiP, chapters, thumbnails) it comes from what other players do, not from what people asked for here. We should add a small feedback link in the player and watch which actions people use (see below) before building Phase 4.

## 7. Analytics (required by CLAUDE.md in the same change)

Add to `content/analytics/events.json`, run `python3 content/analytics/generate.py`, then call the generated functions. No raw strings. **Reuse first:** `subtitles_changed` (web, language) and `subtitle_chosen` (desktop only, language and provider) exist already. Reuse `subtitles_changed` for a subtitle pick and add inputs to it instead of a new event. `playback_started`, `playback_ended` and `playback_failed` stay as they are; the Phase 0 timestamps go into the existing `metrics` of `playback_ended`.

| Event | Inputs (all fixed values or numbers) |
| --- | --- |
| `playback_speed_changed` | speed bucket |
| `audio_track_changed` | language code, source kind (file) |
| `subtitles_changed` (add an optional input) | source kind: online or in_file |
| `subtitle_timing_changed` | kind: shift, stretch, preset, sync_to_line |
| `subtitle_style_changed` | setting kind |
| `pip_toggled`, `shortcut_used` | on/off, key group |
| `skip_used` | kind: intro, outro, chapter |
| `player_gesture_used` | kind: double_tap, hold, swipe |

Never send subtitle text, file names or release names.

## 8. Done looks like

- Phase 0: a written baseline with p50 and p95.
- Each feature: a test in `apps/web/test` for the pure part (key table, shift and stretch maths, remembered values), plus a real browser check in Chrome, Firefox and Safari.
- Time to first frame does not get worse than the Phase 0 baseline, and gets better on the speed track.
- `npm test`, `npx tsc --noEmit` in `apps/web`, `cargo test -p akidev`, and `python3 content/analytics/generate.py --check` pass.

## 9. What was built, and what changed from this plan (2026-12-20)

Built and checked in a real browser (Chrome, a local test file and an HLS copy of it): speed with memory, the new keys, volume memory, the seek bar time and screen-reader text, double-tap seek, the split render, subtitle step, frame-rate fixes, two-point sync, subtitle looks, the shortcuts panel, the `backBufferLength` setting. The unit tests cover the timing maths and the saved values.

Checked later (2026-12-20): saved subtitle timing is reapplied when the file loads (Chrome). Media Session handlers (play, pause, back, forward, seek, next) work (Chrome). The picture-in-picture button and `i` key call the browser (a stubbed call, since the test browser has no PiP). Safari on an iPhone 17 Pro simulator: the player loads, fullscreen goes to the system player, and a double tap on the right third seeks 10 s. A watch party of two Chrome tabs against a local `akidev-server`: the host's jump, the guest's seek and pause all follow, the speed button and keys do nothing in a party, and speed comes back when the party ends.

Still not checked: the browser's own picture-in-picture window, the lock screen on a real device, Firefox and desktop Safari, a real iPhone, and a party with a desktop-app host.

Changed from the plan:
- **Subtitle looks** use the browser's `::cue`, not a DOM layer (section 5, phase 2 item 3), so the iPhone conflict does not arise. ASS is still not drawn.
- **Party speed:** instead of "the host sets it and the protocol carries it", speed is simply off in a party. The protocol is mirrored in Rust and the change is not worth it yet.
- **hls.js preload (Phase 1 item 8) dropped.** The player mounts straight after the source is found, so it saves almost nothing.
- **`End` key dropped:** it would end the film and start the next episode.
- **Hold for 2x, swipe for volume and brightness:** not built. The first conflicts with party speed, and neither is a Reddit complaint.
- **In-file subtitles:** a likely reason they were dropped is now written down in `design.md`: the extract is only complete at the end of a streamed file. It needs a growing-track design before any code.
