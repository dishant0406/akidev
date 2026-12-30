//! The watch page: the video fills the window, and its controls come and go.

use crate::analytics_events::{FrameMeasurement, PlaybackStage};
use crate::backend::Backend;
use crate::captions::{self, Group, Start};
use crate::design::button::{
    control_button, ghost_button, icon_button, primary_button, secondary_button,
};
use crate::design::state::{skeleton, state_card};
use crate::design::tokens::{
    ACCENT, CANVAS, GUTTER, LINE, SURFACE, TEXT, TEXT_DIM, TOP_BAR, WASH_3, color, radius,
};
use crate::episodes::EpisodeList;
use crate::panels::{self, SourceAction, SourcesView, SubtitleAction, SubtitleMenu};
use crate::party::{Party, PartyEvent, Role, party};
use crate::player::{MAX_WIDTH, Player, PlayerState, SubtitleTrack};
use crate::progress::Entry;
use crate::route::{Route, replace};
use crate::runtime;
use akidev_core::links;
use akidev_core::media_id::{self, MediaId, anime_episode_id};
use akidev_core::model::{Detail, Shape};
use akidev_core::providers;
use akidev_core::stream::{Choice, Plan, Resolution, StreamId};
use akidev_core::subtitles::{self, Subtitle};
use akidev_core::torrent::StreamStats;
use akidev_party::{Item, Message, Playback, Readiness, fix};
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{InteractiveElementExt as _, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;

/// Controls hide after this long without the mouse or keyboard.
const HIDE_AFTER: Duration = Duration::from_secs(3);
/// How often the watch position is written to disk.
const SAVE_EVERY: Duration = Duration::from_secs(10);
/// How long a seek or volume message stays up.
const MESSAGE_FOR: Duration = Duration::from_millis(1400);
/// "Next episode" is offered this many seconds before the end.
const NEXT_OFFER: f64 = 40.;
/// How long to wait for the subtitle sites. Playback never waits for them.
const SUBTITLES_WAIT: Duration = Duration::from_secs(8);
/// How far one press of the subtitle timing keys moves them, in seconds.
const SUB_STEP: f64 = 0.1;
/// How often a host tells its party where the picture is while it plays.
const PARTY_BEAT: Duration = Duration::from_secs(2);
/// A guest seeks to catch up no more often than this, so a seek has time to land.
const CATCH_UP_EVERY: Duration = Duration::from_secs(1);
/// A jump of the position bigger than this, between two looks, is a seek.
const SEEK_JUMP: f64 = 1.;
/// A host with company waits at least this long, and at most the longer one, for guests that are
/// still loading before it starts.
/// How long a click waits to see whether it is the first of a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(250);
/// A host is told a guest is buffering no more often than this.
const BUFFER_PING_EVERY: Duration = Duration::from_secs(12);
/// How many times a page switches to another source by itself, for one film.
const SOURCE_TRIES: u8 = 3;
/// A page moves on to another source only this soon after the first one arrived: later, a stall is
/// not the source's fault, and the film would restart on another cut.
const SWITCH_WITHIN: Duration = Duration::from_secs(60);
/// After a switch the host's list of guests is stale for a moment, so it is not believed yet.
const SWITCH_SETTLES: Duration = Duration::from_secs(3);
/// How many of the releases it is trying a host tells its guests, best first.
const SHARED_CANDIDATES: usize = 5;
const HOLD_AT_LEAST: Duration = Duration::from_secs(1);
const HOLD_AT_MOST: Duration = Duration::from_secs(45);

/// What a host last told its party, to know when to tell it again.
#[derive(Default)]
struct PartySync {
    /// When it was last told, or `None` to tell it at the next look.
    told: Option<Instant>,
    /// Where the picture was at the last look, and whether it was playing.
    looked: Option<(Instant, f64, bool)>,
    /// What the host was choosing when it last told, so opening or closing a panel is told at once.
    choosing: Option<String>,
}

/// The side panels. One is open at a time.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Episodes,
    Sources,
    Subtitles,
}

/// The releases the source picker lists. The first call takes seconds, so it has a state.
enum Sources {
    Loading,
    Ready(Vec<Choice>),
    Failed(String),
}

/// Only fixed-space, numeric session measurements reach analytics.
struct Stats {
    title_id: String,
    opened: Instant,
    session: crate::playback_telemetry::Session,
    attempted: bool,
}
impl Stats {
    fn new(title_id: &str) -> Self {
        Self {
            title_id: title_id.to_string(),
            opened: Instant::now(),
            session: Default::default(),
            attempted: false,
        }
    }
    fn finish(&mut self, outcome: &str) {
        if !self.attempted || !self.session.finish() {
            return;
        }
        let s = &self.session;
        let mut metrics = vec![
            ("active_play_ms", s.active_ms as f64),
            ("actual_play_advance_seconds", s.advance_seconds),
            ("stall_count", s.stall_count as f64),
            ("stall_ms", s.stall_ms as f64),
            ("recovery_count", s.recoveries as f64),
            ("buffered_lead_seconds", s.lead),
            (
                "buffered_lead_mean_seconds",
                if s.samples > 0 {
                    s.lead_total / s.samples as f64
                } else {
                    0.0
                },
            ),
            (
                "interval_rate_mean",
                if s.samples > 0 {
                    s.rate_total / s.samples as f64
                } else {
                    0.0
                },
            ),
            ("interval_rate_min", s.rate_min.unwrap_or(0.0)),
            ("interval_samples", s.samples as f64),
        ];
        if let Some(ms) = s.first_frame_ms {
            metrics.push(("first_frame_ms", ms as f64));
        }
        crate::analytics_events::playback_ended(
            None,
            Some(FrameMeasurement::GpuiRenderSubmission),
            Some(&self.title_id),
            Some(outcome),
            &metrics,
        );
    }
}
impl Drop for Stats {
    fn drop(&mut self) {
        self.finish("left");
    }
}

enum Phase {
    Resolving,
    Unavailable(String),
    Playing,
}

/// Stops a background task when the page that wanted its answer goes away.
struct AbortOnDrop(AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The picture. It is its own view so a new frame redraws only the picture, not the page.
struct VideoView {
    frame: Option<Arc<RenderImage>>,
    first_rendered: Option<Instant>,
    _frames: Task<()>,
}

impl VideoView {
    fn new(
        player: Rc<Player>,
        mut frames: mpsc::Receiver<()>,
        cx: &mut Context<Self>,
    ) -> VideoView {
        let task = cx.spawn(async move |view, cx| {
            while frames.next().await.is_some() {
                let taken = view.update(cx, |view, cx| {
                    let Some(new) = player.take_frame() else {
                        return;
                    };
                    if !player.state().video_ready {
                        return;
                    }
                    if let Some(old) = view.frame.replace(new) {
                        cx.drop_image(old, None);
                    }
                    cx.notify();
                });
                if taken.is_err() {
                    break;
                }
            }
        });
        // The last frame stays in the GPU atlas until it is dropped explicitly.
        cx.on_release(|view, cx| {
            if let Some(frame) = view.frame.take() {
                cx.drop_image(frame, None);
            }
        })
        .detach();
        VideoView {
            frame: None,
            first_rendered: None,
            _frames: task,
        }
    }
}

impl Render for VideoView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.frame.is_some() && self.first_rendered.is_none() {
            self.first_rendered = Some(Instant::now());
        }
        div().size_full().bg(rgb(0x000000)).children(
            self.frame
                .clone()
                .map(|image| img(image).size_full().object_fit(ObjectFit::Contain)),
        )
    }
}

pub struct WatchPage {
    id: String,
    parsed: Option<MediaId>,
    detail: Option<Detail>,
    episodes: Option<Entity<EpisodeList>>,
    panel: Option<Panel>,
    /// Asked for the first time the picker opens.
    sources: Option<Sources>,
    /// The subtitles found online, by language. Empty until (and unless) the sites answer.
    online: Vec<Group>,
    /// The sites have answered (or failed to), so "nothing in that language" is known.
    online_ready: bool,
    /// The viewer's language has been looked for in this video, so it is done only once.
    subtitles_started: bool,
    /// The subtitles are the ones saved with a downloaded copy, so the sites are not asked.
    offline_subtitles: bool,
    /// The online subtitle on screen, by id.
    online_in_use: Option<String>,
    /// The language in the subtitle panel whose options are showing.
    language_open: Option<String>,
    /// Where to carry on after the viewer switches release: the same moment, even when it is
    /// too early in the video for progress to offer to resume it.
    resume_from: Option<f64>,
    phase: Phase,
    player: Option<Rc<Player>>,
    video: Option<Entity<VideoView>>,
    state: PlayerState,
    release: Option<String>,
    /// How far the viewer has moved the subtitles, in seconds: later when positive.
    sub_delay: f64,
    /// Which torrent file is playing, to ask how its download is going.
    stream: Option<StreamId>,
    /// The saved copy being played, kept open for as long as it plays.
    saved: Option<crate::saved::Opened>,
    transfer: Option<StreamStats>,
    focus: FocusHandle,
    /// Keys reach the page only once it holds focus, which it takes on its first frame.
    took_focus: bool,
    /// Where the seek bar was last drawn, so a click can be turned into a position.
    bar: Rc<Cell<Bounds<Pixels>>>,
    /// While the seek bar is held: where the viewer has dragged to, 0 to 1.
    scrubbing: Option<f32>,
    controls_visible: bool,
    last_activity: Instant,
    /// A brief message over the picture ("+10s", "Volume 55%").
    message: Option<(String, Instant)>,
    last_saved: Instant,
    /// Set once the end has been dealt with, so the next episode is started only once and
    /// the finished episode is not saved again over it.
    finished: bool,
    resolving: Option<AbortOnDrop>,
    stats: Stats,
    /// This window is a guest in a party, which chooses what plays and when the next episode starts.
    guest: bool,
    party: Entity<Party>,
    party_sync: PartySync,
    /// When a host began waiting for guests that are still loading, or `None` when it is not.
    holding: Option<Instant>,
    /// The speed a guest was last set to, so it is only set when it changes.
    speed: f64,
    /// The bare-hash or file-scoped release a guest last set out to play because the host plays
    /// it, so it is asked for once, even if it could not be found and the best one is playing instead.
    party_tried: Option<String>,
    /// A host selection already given one bounded wait for late provider rows.
    selection_waited: Option<String>,
    /// The releases found for this film, kept so switching to another does not search again.
    plan: Option<Plan>,
    /// The release being opened or played, when one was asked for rather than the best.
    wanted: Option<String>,
    /// The viewer picked `wanted` themselves, so it is never replaced without their say.
    picked: bool,
    /// Bare hashes or file-scoped selections that opened but would not play, or a guest could not get.
    failed: Vec<String>,
    /// How many times this page has moved on to another source.
    switches: u8,
    /// When the host last moved its party to another source.
    switched_at: Option<Instant>,
    /// When the source being played arrived.
    started_at: Option<Instant>,
    /// A guest has found the releases and waits for the host to name or list one.
    waiting_for_host: bool,
    /// The releases a host is trying, for its guests to start on while it is still finding one.
    candidates: Vec<String>,
    /// The host's picture was paused because a panel opened; it starts again when the panel closes.
    panel_pause: bool,
    last_catch_up: Instant,
    /// Counts clicks on the picture, so one that a double click follows is dropped.
    click_seq: u64,
    /// The role last seen, so a change of role starts the party's bookkeeping afresh.
    last_role: Role,
    /// When the host was last told a guest is buffering, so it is told now and then, not every look.
    last_buffer_ping: Option<Instant>,
    _party_changes: Subscription,
    _party_requests: Subscription,
    _tick: Task<()>,
}

impl WatchPage {
    pub fn new(id: String, cx: &mut Context<Self>) -> WatchPage {
        let parsed = media_id::parse(&id);

        if let Some(parsed) = &parsed {
            let key = parsed.key();
            let current = id.clone();
            crate::task::load(
                cx,
                async move { providers::detail(&key).await },
                move |page, detail, cx| {
                    if let Some(detail) = detail
                        .as_ref()
                        .filter(|detail| detail.media.kind.shape() != Shape::Movie)
                    {
                        page.episodes =
                            Some(cx.new(|_| EpisodeList::new(detail, Some(current), true)));
                    }
                    if detail.is_none() {
                        crate::route::toast("Couldn't load this title's details.", cx);
                    }
                    page.find_subtitles(detail.as_ref(), cx);
                    page.detail = detail;
                    cx.notify();
                },
            );
        }

        // Playback state is polled, not pushed: a few times a second is plenty for a clock
        // and a seek bar, and it keeps the player thread free of the UI.
        let tick = cx.spawn(async move |page, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if page.update(cx, |page, cx| page.tick(cx)).is_err() {
                    break;
                }
            }
        });

        cx.on_release(|page, cx| {
            page.save_progress(cx);
            page.leave_party(cx);
        })
        .detach();

        let party = party(cx);
        let party_changes = cx.observe(&party, |page, party, cx| {
            let role = party.read(cx).role();
            page.guest = role == Role::Guest;
            // A new role is a new party, so what was last told to the old one is not remembered.
            if role != page.last_role {
                page.last_role = role;
                page.party_sync = PartySync::default();
                page.panel_pause = false;
            }
            cx.notify();
        });
        let party_requests = cx.subscribe(&party, |page, _, event: &PartyEvent, cx| {
            page.on_party_request(event, cx)
        });

        let mut page = WatchPage {
            stats: Stats::new(&id),
            id,
            parsed,
            detail: None,
            episodes: None,
            panel: None,
            sources: None,
            online: Vec::new(),
            online_ready: false,
            subtitles_started: false,
            offline_subtitles: false,
            online_in_use: None,
            language_open: None,
            resume_from: None,
            phase: Phase::Resolving,
            player: None,
            video: None,
            state: PlayerState::default(),
            release: None,
            sub_delay: 0.,
            stream: None,
            saved: None,
            transfer: None,
            focus: cx.focus_handle(),
            took_focus: false,
            bar: Rc::new(Cell::new(Bounds::default())),
            scrubbing: None,
            controls_visible: true,
            last_activity: Instant::now(),
            message: None,
            last_saved: Instant::now(),
            finished: false,
            resolving: None,
            guest: party.read(cx).role() == Role::Guest,
            party,
            party_sync: PartySync::default(),
            holding: None,
            speed: 1.,
            party_tried: None,
            selection_waited: None,
            plan: None,
            wanted: None,
            picked: false,
            failed: Vec::new(),
            switches: 0,
            switched_at: None,
            started_at: None,
            waiting_for_host: false,
            candidates: Vec::new(),
            panel_pause: false,
            last_catch_up: Instant::now(),
            click_seq: 0,
            last_role: Role::None,
            last_buffer_ping: None,
            _party_changes: party_changes,
            _party_requests: party_requests,
            _tick: tick,
        };
        page.start(false, cx);
        page
    }

    /// Looks for a source and starts playing it. `fresh` forgets a torrent that already
    /// failed, for a retry.
    fn start(&mut self, fresh: bool, cx: &mut Context<Self>) {
        if fresh {
            self.plan = None;
            self.failed.clear();
            self.selection_waited = None;
            self.switches = 0;
        }
        self.picked = false;
        // A guest plays the very release the host plays, so everyone sees the same cut; if that is
        // gone it says so, rather than play another one out of step.
        let wanted = self.party_release(cx);
        self.party_tried = wanted.clone();
        self.begin(wanted, fresh, cx);
    }

    /// The release the party's host plays of this very film or episode, for a guest.
    fn host_release(&self, cx: &App) -> Option<String> {
        let party = self.party.read(cx);
        if party.role() != Role::Guest {
            return None;
        }
        match party.item() {
            Some(Item::Video { id, release, .. }) if *id == self.id => release.clone(),
            _ => None,
        }
    }

    /// What a guest sets out to play: the host's release, or while the host is still finding one,
    /// the first it is trying, so the guest joins that swarm in the meantime.
    fn party_release(&self, cx: &App) -> Option<String> {
        self.host_release(cx).or_else(|| {
            let party = self.party.read(cx);
            match party.item() {
                Some(Item::Video { id, candidates, .. })
                    if party.role() == Role::Guest && *id == self.id =>
                {
                    candidates.first().cloned()
                }
                _ => None,
            }
        })
    }

    /// A guest follows the host to the release it plays, from where the host is: the one the host
    /// picked, or the one it moved the party to.
    fn follow_release(&mut self, cx: &mut Context<Self>) {
        if !self.guest {
            return;
        }
        let Some(release) = self.party_release(cx) else {
            return;
        };
        if self.party_tried.as_deref() == Some(release.as_str())
            || self
                .stream
                .as_ref()
                .is_some_and(|stream| stream.selection_id().eq_ignore_ascii_case(&release))
        {
            return;
        }
        self.party_tried = Some(release.clone());
        if let Some(target) = self.party.read(cx).target() {
            self.resume_from = Some(target.position_now());
        }
        self.begin(Some(release), false, cx);
    }

    /// A guest that waits for the host to name a release stops waiting once the host is no longer
    /// finding one: it has none to name.
    fn give_up_waiting_for_host(&mut self, cx: &mut Context<Self>) {
        let host_finding = self
            .party
            .read(cx)
            .target()
            .is_some_and(|target| target.playback.choosing.is_some());
        if self.waiting_for_host && !host_finding {
            self.waiting_for_host = false;
            self.resolved(
                Resolution::Unavailable {
                    reason: "The host could not find a source either.".into(),
                },
                cx,
            );
        }
    }

    /// A host moves its party to the next source when a guest cannot get the one it plays, early in
    /// the film, a few times. Guests never choose another source alone, so everyone stays on one cut.
    fn switch_for_trouble(&mut self, cx: &mut Context<Self>) {
        let party = self.party.read(cx);
        if party.role() != Role::Host
            || self.picked
            || self.switches >= SOURCE_TRIES
            || !self.is_the_party_item(cx)
            || self
                .switched_at
                .is_some_and(|at| at.elapsed() < SWITCH_SETTLES)
            || !self.is_early()
        {
            return;
        }
        let troubled = party.troubled();
        let Some(Item::Video {
            release: Some(release),
            ..
        }) = party.item().cloned()
        else {
            return;
        };
        if troubled.is_empty() {
            return;
        }
        self.failed.push(release);
        self.switches += 1;
        self.switched_at = Some(Instant::now());
        self.begin(None, false, cx);
        self.say(
            format!(
                "{} could not load that source, trying another…",
                troubled.join(", ")
            ),
            cx,
        );
    }

    /// Whether the source has not yet been playing for long.
    fn is_early(&self) -> bool {
        self.started_at
            .is_none_or(|at| at.elapsed() < SWITCH_WITHIN)
    }

    /// A source that opened but will not play is swapped for the next best, unless the viewer
    /// picked it or this is a guest, who plays what the host plays.
    fn try_another_source(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(stream) = &self.stream else {
            return false;
        };
        if self.guest || self.picked || self.switches >= SOURCE_TRIES || !self.is_early() {
            return false;
        }
        self.failed.push(stream.selection_id());
        self.stats.finish("failed");
        self.switches += 1;
        self.begin(None, false, cx);
        self.say("That source would not play, trying another…", cx);
        true
    }

    /// Gives up the release that was asked for, and plays the next best.
    fn skip_wanted(&mut self, cx: &mut Context<Self>) {
        if let Some(release) = self.wanted.take() {
            self.failed.push(release);
        }
        self.picked = false;
        self.begin(None, false, cx);
    }

    /// Plays the release with this info hash, from where the viewer is.
    fn play_release(&mut self, info_hash: String, cx: &mut Context<Self>) {
        self.panel = None;
        self.picked = true;
        self.begin(Some(info_hash), false, cx);
    }

    /// Opens a release and plays it: the one asked for, or else the best that works.
    fn begin(&mut self, release: Option<String>, fresh: bool, cx: &mut Context<Self>) {
        self.save_progress(cx);
        if release.is_some() && self.state.position > 0. {
            self.resume_from = Some(self.state.position);
        }
        self.stats.finish("left");
        self.stats = Stats::new(&self.id);
        self.stats.attempted = true;
        self.online_in_use = None;
        self.subtitles_started = false;
        self.offline_subtitles = false;
        self.player = None;
        self.video = None;
        self.stream = None;
        self.saved = None;
        self.transfer = None;
        self.state = PlayerState::default();
        self.phase = Phase::Resolving;
        self.wanted = release.clone();
        self.started_at = None;
        self.waiting_for_host = false;
        // Whatever was still being found for the last release is no longer wanted.
        self.resolving = None;
        self.controls_visible = true;
        cx.notify();

        // A copy saved in the library plays at once: no search, no swarm, no buffering. Not after
        // a source failed, or the same copy would be played again.
        if (release.is_some() || self.failed.is_empty())
            && let Some(resolution) = self.saved_copy(release.as_deref(), cx)
        {
            self.resolved(resolution, cx);
            self.say("Playing from your downloads", cx);
            return;
        }
        self.open(release, fresh, cx);
    }

    /// Finds the releases, once for the page, and opens one of them.
    fn open(&mut self, release: Option<String>, fresh: bool, cx: &mut Context<Self>) {
        // A link names its own copy, so there is nothing to search the torrents for.
        if let Some(link) = release.clone().filter(|release| links::is_link(release)) {
            let (id, failed) = (self.id.clone(), self.failed.clone());
            self.await_resolution(
                async move {
                    link_resolution(&id, Some(&link), &failed)
                        .await
                        .unwrap_or_else(|| Resolution::Unavailable {
                            reason: "That download link is no longer there.".into(),
                        })
                },
                cx,
            );
            return;
        }
        let streamer = cx.global::<Backend>().streamer.clone();
        let Some(plan) = self.plan.clone() else {
            let id = self.id.clone();
            let handle = runtime::spawn(async move {
                let streamer = streamer
                    .get()
                    .await
                    .map_err(|error| format!("Streaming could not start: {error}"))?;
                streamer.plan(&id).await
            });
            self.resolving = Some(AbortOnDrop(handle.abort_handle()));
            cx.spawn(async move |page, cx| {
                // An aborted task means the page was left or went on to another release.
                let Ok(found) = handle.await else { return };
                let _ = page.update(cx, |page, cx| match found {
                    Ok(plan) => {
                        page.plan = Some(plan);
                        page.open(release, fresh, cx);
                    }
                    Err(reason) => page.resolved(Resolution::Unavailable { reason }, cx),
                });
            })
            .detach();
            return;
        };
        let left = plan.without(&self.failed);
        self.candidates = match release {
            Some(_) => Vec::new(),
            None => left.candidate_hashes(SHARED_CANDIDATES),
        };
        let wanted = match &release {
            Some(selection) => chosen_plan(&plan, selection),
            None => Some(left),
        };
        let Some(wanted) = wanted else {
            // The host may have picked a row that arrived after this guest's first snapshot.
            // Give the existing provider tail one bounded wait before declaring it missing.
            if self.guest
                && release.is_some()
                && self.host_release(cx).as_deref() == release.as_deref()
                && self.selection_waited.as_deref() != release.as_deref()
                && plan.live.is_some()
            {
                self.selection_waited = release.clone();
                let handle = runtime::spawn(async move {
                    plan.latest_until(Instant::now() + Duration::from_secs(8))
                        .await
                });
                self.resolving = Some(AbortOnDrop(handle.abort_handle()));
                cx.spawn(async move |page, cx| {
                    let Ok(latest) = handle.await else { return };
                    let _ = page.update(cx, |page, cx| {
                        page.plan = Some(latest);
                        page.open(release, fresh, cx);
                    });
                })
                .detach();
                return;
            }
            // A guess at the host's release that this device never found is no failure: the host
            // has not chosen yet.
            if !self.guest || self.host_release(cx).is_some() {
                self.resolved(
                    Resolution::Unavailable {
                        reason: "That release is no longer listed. Pick another.".into(),
                    },
                    cx,
                );
            }
            return;
        };
        // A guest does not choose: until the host names a release or lists the ones it is trying,
        // it has found them and waits.
        if self.guest && release.is_none() {
            self.waiting_for_host = true;
            return;
        }
        let (failed, pinned) = (self.failed.clone(), release.is_some());
        self.await_resolution(
            async move {
                let resolution = match streamer.get().await {
                    Ok(streamer) => streamer.resolve_plan(&wanted, fresh).await,
                    Err(error) => Resolution::Unavailable {
                        reason: format!("Streaming could not start: {error}"),
                    },
                };
                // No torrent would play, and the viewer did not ask for one in particular.
                if pinned || !matches!(resolution, Resolution::Unavailable { .. }) {
                    return resolution;
                }
                link_resolution(&wanted.id, None, &failed)
                    .await
                    .unwrap_or(resolution)
            },
            cx,
        );
    }

    fn await_resolution(
        &mut self,
        resolution: impl Future<Output = Resolution> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let handle = runtime::spawn(resolution);
        self.resolving = Some(AbortOnDrop(handle.abort_handle()));
        cx.spawn(async move |page, cx| {
            let Ok(resolution) = handle.await else { return };
            let _ = page.update(cx, |page, cx| page.resolved(resolution, cx));
        })
        .detach();
    }

    /// The saved copy of this film or episode (of `release` when one is asked for), ready to play.
    fn saved_copy(&mut self, release: Option<&str>, cx: &App) -> Option<Resolution> {
        let library = &cx.global::<Backend>().library;
        let selected = match release {
            Some(selection) => Some(akidev_core::model::Release::parse_selection_id(selection)?),
            None => None,
        };
        let item =
            library.saved_video(&self.id, selected.as_ref().map(|(hash, _)| hash.as_str()))?;
        if selected.is_some() && !saved_file_matches(selected?.1, item.file_index) {
            return None;
        }
        let sealed = match library.open(&item) {
            Ok(sealed) => sealed,
            Err(error) => {
                tracing::warn!(
                    "[library] the saved copy of {} cannot be played: {error}",
                    self.id
                );
                return None;
            }
        };
        let opened = crate::saved::Opened::new(sealed);
        let url = opened.address().to_string();
        self.saved = Some(opened);
        // The subtitles chosen when it was downloaded are used as they are, with no network.
        let kept = library.saved_subtitles(&item.id);
        if !kept.is_empty() {
            let subtitles = kept
                .into_iter()
                .enumerate()
                .map(|(index, (saved, path))| Subtitle {
                    id: format!("saved-{index}"),
                    provider: "library".into(),
                    lang: saved.lang,
                    language: saved.language.clone(),
                    label: saved.language,
                    url: format!("{}{}", captions::SAVED, path.display()),
                    format: None,
                    hearing_impaired: false,
                })
                .collect();
            self.online = captions::group(subtitles);
            self.online_ready = true;
            self.offline_subtitles = true;
        }
        Some(Resolution::Ready {
            url,
            release: item.title,
            stream: StreamId {
                info_hash: item.release.unwrap_or_default(),
                file_index: item.file_index.unwrap_or(0) as usize,
                selection: release.map(str::to_string),
            },
        })
    }

    fn resolved(&mut self, resolution: Resolution, cx: &mut Context<Self>) {
        let (url, release, stream) = match resolution {
            Resolution::Ready {
                url,
                release,
                stream,
            } => (url, release, stream),
            Resolution::Unavailable { reason } => {
                crate::analytics_events::playback_failed(
                    PlaybackStage::NoSource,
                    None,
                    None,
                    Some(&self.id),
                );
                self.stats.finish("failed");
                self.phase = Phase::Unavailable(reason);
                cx.notify();
                return;
            }
        };
        let backend = cx.global::<Backend>();
        let resume = self
            .resume_from
            .take()
            .or_else(|| backend.progress.resume_at(&self.id));
        let (volume, muted) = (backend.volume, backend.muted);
        let (sender, receiver) = mpsc::channel::<()>(1);
        match Player::start(&url, resume, volume, muted, sender) {
            Ok(player) => {
                let player = Rc::new(player);
                self.video = Some(cx.new(|cx| VideoView::new(player.clone(), receiver, cx)));
                self.player = Some(player);
                self.release = Some(release);
                self.started_at = Some(Instant::now());
                self.sub_delay = 0.;
                self.rank_online();
                self.stream = Some(stream);
                self.phase = Phase::Playing;
                // The picture has the sound to itself.
                crate::music_player::pause(cx);
                if let Some(player) = self.player.clone() {
                    self.hold_for_party(&player, cx);
                }
            }
            Err(error) => {
                crate::analytics_events::playback_failed(
                    PlaybackStage::Player,
                    None,
                    None,
                    Some(&self.id),
                );
                self.stats.finish("failed");
                crate::analytics::error("player_start", "The native player could not start");
                self.phase = Phase::Unavailable(error);
            }
        }
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if is_playing(&self.phase, &self.state) {
            cx.global_mut::<Backend>().last_playing = Some(Instant::now());
        }
        self.follow_release(cx);
        self.give_up_waiting_for_host(cx);
        self.switch_for_trouble(cx);
        self.report_readiness(cx);
        let Some(player) = self.player.clone() else {
            // A host keeps its party told that it is finding the source.
            if self.party.read(cx).role() == Role::Host {
                self.tell_party(cx);
            }
            return;
        };
        let state = player.state();
        if let Some(first) = self
            .video
            .as_ref()
            .and_then(|video| video.read(cx).first_rendered)
            && self.stats.session.frame(
                first
                    .saturating_duration_since(self.stats.opened)
                    .as_millis() as u64,
            )
        {
            crate::analytics_events::playback_started(
                None,
                FrameMeasurement::GpuiRenderSubmission,
                Some(&self.id),
                self.stats.session.first_frame_ms.map(|ms| ms as f64),
            );
        }
        self.stats
            .session
            .sample(crate::playback_telemetry::Sample {
                ms: self
                    .stats
                    .opened
                    .elapsed()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                position: state.position,
                paused: state.paused,
                seeking: state.seeking || self.scrubbing.is_some(),
                buffering: state.buffering,
                ended: state.ended,
                lead: state.buffered_lead,
            });

        if let Some(error) = &state.error {
            if self.try_another_source(cx) {
                return;
            }
            self.stats.finish("failed");
            self.phase = Phase::Unavailable(format!("The video could not be played: {error}"));
            self.player = None;
            self.video = None;
            self.controls_visible = true;
            cx.notify();
            return;
        }

        let mut changed = state != self.state;
        self.state = state;

        // What the next episode and the next visit start at.
        let backend = cx.global_mut::<Backend>();
        (backend.volume, backend.muted) = (self.state.volume, self.state.muted);

        let transfer = match (&self.stream, cx.global::<Backend>().streamer.running()) {
            (Some(stream), Some(streamer)) => streamer.stats(stream),
            _ => None,
        };
        if transfer != self.transfer {
            self.transfer = transfer;
            changed = true;
        }

        let idle = self.last_activity.elapsed() > HIDE_AFTER;
        let hide = idle
            && !self.state.paused
            && !self.state.buffering
            && self.scrubbing.is_none()
            && self.panel.is_none();
        if hide && self.controls_visible {
            self.controls_visible = false;
            changed = true;
        }
        if self
            .message
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed() > MESSAGE_FOR)
        {
            self.message = None;
            changed = true;
        }
        self.start_subtitles(cx);
        if self.last_saved.elapsed() > SAVE_EVERY && !self.state.paused {
            self.save_progress(cx);
        }
        // An end well short of the duration is a cut-off stream, not a finished episode.
        let watched = self.state.duration > 0. && self.state.position >= self.state.duration * 0.9;
        if self.state.ended {
            self.stats.finish(if watched { "ended" } else { "failed" });
        }
        if self.state.ended && !self.finished && watched {
            self.finish(cx);
        }
        self.hold_tick(&player, cx);
        self.party_tick(&player, cx);
        if changed {
            cx.notify();
        }
    }

    /// Remembers where the viewer is, so Home can offer to carry on.
    fn save_progress(&mut self, cx: &mut App) {
        if self.finished {
            return;
        }
        let (Some(detail), true) = (
            &self.detail,
            self.state.duration > 0. && self.state.position > 0.,
        ) else {
            return;
        };
        let entry = Entry::new(
            detail.media.clone(),
            self.id.clone(),
            self.state.position,
            self.state.duration,
        );
        cx.global_mut::<Backend>().progress.record(entry);
        self.last_saved = Instant::now();
    }

    /// The end of the video: the next episode is remembered as where to carry on, and starts.
    /// A film or a last episode is simply forgotten.
    fn finish(&mut self, cx: &mut Context<Self>) {
        self.finished = true;
        let Some(detail) = &self.detail else { return };
        let next = self.neighbour(1);
        let entry = match &next {
            Some(next) => Entry::new(detail.media.clone(), next.clone(), 0., 0.),
            None => Entry::new(
                detail.media.clone(),
                self.id.clone(),
                self.state.duration,
                self.state.duration,
            ),
        };
        cx.global_mut::<Backend>().progress.record(entry);
        if let Some(next) = next {
            replace(Route::Watch { id: next }, cx);
        }
    }

    /// How this page is doing with its video, for the party's host to see.
    fn readiness(&self) -> Readiness {
        match &self.phase {
            Phase::Resolving => Readiness::Loading,
            Phase::Unavailable(_) => Readiness::Trouble,
            Phase::Playing => {
                if self.state.buffering || self.state.duration <= 0. || !self.state.video_ready {
                    Readiness::Loading
                } else {
                    Readiness::Ready
                }
            }
        }
    }

    /// A guest tells the host how it is doing with this video.
    fn report_readiness(&mut self, cx: &mut Context<Self>) {
        // Named the way the host names it, release and all, so the host knows which one is ready.
        let key = match self.party.read(cx).item() {
            // A guest that got going on a release before the host named it says which, so what it
            // says of one release is not taken for another.
            Some(Item::Video { id, .. })
                if *id == self.id && self.guest && self.party_tried.is_some() =>
            {
                format!("{id}#{}", self.party_tried.as_deref().unwrap_or_default())
            }
            Some(item @ Item::Video { id, .. }) if *id == self.id => item.key(),
            _ => self.id.clone(),
        };
        let state = self.readiness();
        self.party
            .update(cx, |party, _| party.set_status(state, Some(key)));
    }

    /// A host with company starts paused, and waits for the guests to be ready; a guest starts
    /// when the host does.
    fn hold_for_party(&mut self, player: &Player, cx: &mut Context<Self>) {
        let party = self.party.read(cx);
        match party.role() {
            Role::Host if party.has_company() => {
                player.set_pause(true);
                self.holding = Some(Instant::now());
            }
            Role::Guest => player.set_pause(true),
            _ => {}
        }
    }

    /// Starts a held film once the guests are ready, or after a while whether they are or not.
    fn hold_tick(&mut self, player: &Player, cx: &mut Context<Self>) {
        let Some(since) = self.holding else { return };
        let party = self.party.read(cx);
        let waiting = party.waiting_for();
        let release = party.role() != Role::Host
            || since.elapsed() >= HOLD_AT_MOST
            || (waiting.is_empty() && since.elapsed() >= HOLD_AT_LEAST);
        if release {
            self.holding = None;
            player.set_pause(false);
        } else {
            let who = if waiting.is_empty() {
                "everyone".to_string()
            } else {
                waiting.join(", ")
            };
            self.say(format!("Waiting for {who}…"), cx);
        }
    }

    /// A host tells its party where the picture is; a guest is kept where the host is.
    fn party_tick(&mut self, player: &Player, cx: &mut Context<Self>) {
        match self.party.read(cx).role() {
            Role::Host => {
                self.pause_for_panel(player, cx);
                self.tell_party(cx);
                self.ping_for_buffering(cx);
            }
            Role::Guest => {
                self.follow_party(player, cx);
                let party = self.party.read(cx);
                if party.reconnecting() {
                    self.say("Getting back into the party…", cx);
                } else if party.host_silent() {
                    self.say("No word from the host…", cx);
                }
            }
            Role::None => {}
        }
        if self.party.read(cx).role() != Role::Guest && self.speed != 1. {
            self.speed = 1.;
            player.set_speed(1.);
        }
    }

    /// A host whose picture is moving while a guest is still buffering is told so now and then:
    /// the guest catches up on its own, and the host may prefer to pause and wait for it.
    fn ping_for_buffering(&mut self, cx: &mut Context<Self>) {
        if self.holding.is_some() || self.state.paused {
            return;
        }
        let waiting = self.party.read(cx).waiting_for();
        if waiting.is_empty()
            || self
                .last_buffer_ping
                .is_some_and(|at| at.elapsed() < BUFFER_PING_EVERY)
        {
            return;
        }
        self.last_buffer_ping = Some(Instant::now());
        let who = waiting.join(", ");
        let verb = if waiting.len() > 1 { "are" } else { "is" };
        self.say(
            format!("{who} {verb} buffering. Pause to wait for them."),
            cx,
        );
    }

    /// What is playing, as the party names it: the film and the release this window plays.
    fn party_item(&self) -> Item {
        let release = match &self.stream {
            Some(stream) => Some(stream.selection_id()),
            None => self.wanted.clone(),
        };
        Item::Video {
            id: self.id.clone(),
            candidates: if release.is_none() {
                self.candidates.clone()
            } else {
                Vec::new()
            },
            release,
        }
    }

    /// What the host is choosing while a panel is open, for the guests to say so.
    fn choosing(&self) -> Option<&'static str> {
        if matches!(self.phase, Phase::Resolving) {
            return Some("finding");
        }
        self.panel.map(|panel| match panel {
            Panel::Sources => "source",
            Panel::Episodes => "episode",
            Panel::Subtitles => "subtitles",
        })
    }

    /// A host with a panel open pauses the picture, so everyone waits while it chooses, and
    /// starts it again when the panel closes, if it was playing.
    fn pause_for_panel(&mut self, player: &Player, cx: &mut Context<Self>) {
        let opens = self.panel.is_some()
            && !self.panel_pause
            && !self.state.paused
            && self.party.read(cx).has_company()
            && self.is_the_party_item(cx);
        if opens {
            player.set_pause(true);
            self.panel_pause = true;
        } else if self.panel.is_none() && self.panel_pause {
            // Even if the guests have gone in the meantime.
            self.panel_pause = false;
            // A new release holds the start itself, until the guests have it.
            if self.holding.is_none() && self.state.paused {
                player.set_pause(false);
            }
        }
    }

    /// Tells the party what is playing when it has changed (paused, played, seeked), and every
    /// couple of seconds while it plays.
    fn tell_party(&mut self, cx: &mut Context<Self>) {
        // Playing means the picture is moving: a host that is still buffering is not, and one that
        // is still finding its source has not started, so it says where it will.
        let (position, playing) = match self.player {
            Some(_) => (
                self.state.position,
                !self.state.paused && !self.state.buffering,
            ),
            None => (
                self.resume_from
                    .or_else(|| cx.global::<Backend>().progress.resume_at(&self.id))
                    .unwrap_or(0.),
                false,
            ),
        };
        let now = Instant::now();
        let item = self.party_item();
        let item_changed = self.party.read(cx).item() != Some(&item);
        let choosing = self.choosing();
        let panel_changed = self.party_sync.choosing.as_deref() != choosing;
        self.party_sync.choosing = choosing.map(str::to_string);
        let changed = panel_changed
            || item_changed
            || match self.party_sync.looked {
                Some((at, was, was_playing)) => {
                    let expected = if was_playing {
                        was + at.elapsed().as_secs_f64()
                    } else {
                        was
                    };
                    was_playing != playing || (position - expected).abs() > SEEK_JUMP
                }
                None => true,
            };
        self.party_sync.looked = Some((now, position, playing));
        let due = self
            .party_sync
            .told
            .is_none_or(|told| told.elapsed() >= PARTY_BEAT);
        if !changed && !due {
            return;
        }
        let heartbeat = !changed && self.party_sync.told.is_some();
        self.party_sync.told = Some(now);
        let playback = Playback {
            item: Some(item),
            playing,
            position,
            choosing: choosing.map(str::to_string),
        };
        self.party
            .update(cx, |party, _| party.publish(playback, heartbeat));
    }

    /// Plays or pauses, and seeks or runs a little faster or slower, to be where the host is.
    fn follow_party(&mut self, player: &Player, cx: &mut Context<Self>) {
        let Some(target) = self.party.read(cx).target().cloned() else {
            return;
        };
        // The host has stopped, or is playing something else.
        match &target.playback.item {
            None => {
                if !self.state.paused {
                    player.set_pause(true);
                }
                return;
            }
            Some(Item::Video { id, .. }) if *id == self.id => {}
            // What else the party plays is another page's to show.
            Some(_) => return,
        }
        // The host has a panel open, so everyone waits with the picture paused.
        if target.playback.choosing.is_some() {
            if !self.state.paused {
                player.set_pause(true);
            }
            return;
        }
        // Until the picture has loaded there is no position to correct.
        if self.state.duration <= 0. {
            return;
        }
        let playing = target.playback.playing;
        let change = fix(self.state.position, target.position_now(), playing);
        if let Some(to) = change.seek
            && self.last_catch_up.elapsed() >= CATCH_UP_EVERY
        {
            player.seek_to(to);
            self.last_catch_up = Instant::now();
        }
        if (change.speed - self.speed).abs() > f64::EPSILON {
            player.set_speed(change.speed);
            self.speed = change.speed;
        }
        if playing == self.state.paused {
            player.set_pause(!playing);
        }
    }

    /// This video is what the party is playing.
    fn is_the_party_item(&self, cx: &App) -> bool {
        matches!(
            self.party.read(cx).item(),
            Some(Item::Video { id, .. }) if *id == self.id
        )
    }

    /// A host does what a guest asked for, while this video is what the party is playing.
    fn on_party_request(&mut self, event: &PartyEvent, cx: &mut Context<Self>) {
        if !self.is_the_party_item(cx) {
            return;
        }
        let Some(player) = &self.player else { return };
        match event {
            PartyEvent::Play => player.set_pause(false),
            PartyEvent::Pause => player.set_pause(true),
            PartyEvent::Seek(to) => {
                let end = if self.state.duration > 0. {
                    self.state.duration
                } else {
                    *to
                };
                player.seek_to(to.clamp(0., end));
            }
        }
        // The party hears of it at the next look.
        self.party_sync.told = None;
        cx.notify();
    }

    /// A host who leaves the film tells the party nothing is playing, so guests do not carry on
    /// without it.
    fn leave_party(&mut self, cx: &mut App) {
        if self.party.read(cx).role() == Role::Host && self.is_the_party_item(cx) {
            let nothing = Playback {
                item: None,
                playing: false,
                position: 0.,
                choosing: None,
            };
            self.party
                .update(cx, |party, _| party.publish(nothing, false));
        }
    }

    /// A click plays or pauses, a double click is fullscreen and plays nothing: so a click waits a
    /// moment to see whether another follows.
    fn clicked_picture(&mut self, count: usize, cx: &mut Context<Self>) {
        self.click_seq += 1;
        if count > 1 {
            return;
        }
        let seq = self.click_seq;
        cx.spawn(async move |page, cx| {
            cx.background_executor().timer(DOUBLE_CLICK).await;
            let _ = page.update(cx, |page, cx| {
                if page.click_seq == seq {
                    page.toggle_pause(cx);
                }
            });
        })
        .detach();
    }

    /// Plays or pauses. A guest asks the host, and the picture follows when the host does it.
    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        if self.guest {
            let message = if self.state.paused {
                Message::Play
            } else {
                Message::Pause
            };
            self.party.read(cx).ask(message);
            self.activity(cx);
            return;
        }
        self.with_player(cx, Player::toggle_pause);
    }

    fn seek_by(&mut self, seconds: f64, cx: &mut Context<Self>) {
        if self.guest {
            // With no length known there is nowhere to clamp to, and a seek would only rewind.
            if self.state.duration <= 0. {
                return;
            }
            let to = (self.state.position + seconds).clamp(0., self.state.duration);
            self.party.read(cx).ask(Message::Seek { position: to });
            self.activity(cx);
            return;
        }
        self.stats.session.reset_interval();
        self.with_player(cx, |player| player.seek_by(seconds));
    }

    fn seek_to(&mut self, seconds: f64, cx: &mut Context<Self>) {
        if self.guest {
            self.party.read(cx).ask(Message::Seek { position: seconds });
            cx.notify();
            return;
        }
        self.stats.session.reset_interval();
        if let Some(player) = &self.player {
            player.seek_to(seconds);
        }
        cx.notify();
    }

    /// Any input brings the controls back.
    fn activity(&mut self, cx: &mut Context<Self>) {
        self.last_activity = Instant::now();
        if !self.controls_visible {
            self.controls_visible = true;
            cx.notify();
        }
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.message = Some((text.into(), Instant::now()));
        cx.notify();
    }

    /// The episode before (`-1`) or after (`1`) this one, if there is one.
    fn neighbour(&self, delta: i32) -> Option<String> {
        // The host chooses what plays next.
        if self.guest {
            return None;
        }
        let parsed = self.parsed.as_ref()?;
        let detail = self.detail.as_ref()?;
        match parsed.kind.shape() {
            Shape::Movie => None,
            Shape::Anime => {
                let next = i64::from(parsed.episode?) + i64::from(delta);
                let count = i64::from(detail.media.episodes.unwrap_or(0));
                (next >= 1 && next <= count)
                    .then(|| anime_episode_id(parsed.kind, &parsed.provider_id, next as u32))
            }
            Shape::Series => {
                let mut episodes: Vec<_> = detail.episodes.iter().collect();
                episodes.sort_by_key(|e| (e.season, e.number));
                let at = episodes.iter().position(|e| e.id == self.id)?;
                let next = at as i64 + i64::from(delta);
                usize::try_from(next)
                    .ok()
                    .and_then(|index| episodes.get(index))
                    .map(|e| e.id.clone())
            }
        }
    }

    /// The seek bar position under `x`, 0 to 1.
    fn bar_fraction(&self, x: Pixels) -> f32 {
        let bar = self.bar.get();
        if bar.size.width <= px(0.) {
            return 0.;
        }
        ((x - bar.origin.x) / bar.size.width).clamp(0., 1.)
    }

    fn finish_scrub(&mut self, cx: &mut Context<Self>) {
        let Some(fraction) = self.scrubbing.take() else {
            return;
        };
        if self.state.duration > 0. {
            self.seek_to(f64::from(fraction) * self.state.duration, cx);
        }
        cx.notify();
    }

    fn with_player(&mut self, cx: &mut Context<Self>, action: impl FnOnce(&Player)) {
        if let Some(player) = &self.player {
            action(player);
        }
        self.activity(cx);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.activity(cx);
        // Shortcuts with Cmd or Ctrl belong to the system (Cmd-C is not "subtitles").
        if event.keystroke.modifiers.modified() {
            return;
        }
        let key = event.keystroke.key.as_str();
        // Holding a toggle must not flicker it; seeking and volume are meant to repeat.
        let repeats = matches!(key, "left" | "right" | "up" | "down");
        if event.is_held && !repeats {
            return;
        }
        match key {
            "space" | "k" => self.toggle_pause(cx),
            "left" => {
                self.seek_by(-10., cx);
                self.say("−10s", cx);
            }
            "right" => {
                self.seek_by(10., cx);
                self.say("+10s", cx);
            }
            "up" => {
                self.with_player(cx, |player| player.change_volume(5.));
                self.say(
                    format!("Volume {}%", (self.state.volume + 5.).min(100.) as u32),
                    cx,
                );
            }
            "down" => {
                self.with_player(cx, |player| player.change_volume(-5.));
                self.say(
                    format!("Volume {}%", (self.state.volume - 5.).max(0.) as u32),
                    cx,
                );
            }
            "m" => self.with_player(cx, Player::toggle_mute),
            "c" => self.with_player(cx, Player::cycle_subtitles),
            // Subtitles that come early or late are put right a tenth of a second at a time.
            "z" | "x" => {
                let step = if key == "z" { -SUB_STEP } else { SUB_STEP };
                self.sub_delay = ((self.sub_delay + step) * 10.).round() / 10.;
                self.with_player(cx, |player| player.shift_subtitles(step));
                let text = if self.sub_delay == 0. {
                    "Subtitle timing: in step".to_string()
                } else {
                    format!("Subtitle timing: {:+.1}s", self.sub_delay)
                };
                self.say(text, cx);
            }
            "a" => self.with_player(cx, Player::cycle_audio),
            "e" if self.episodes.is_some() && !self.guest => self.toggle_panel(Panel::Episodes, cx),
            "n" => {
                if let Some(next) = self.neighbour(1) {
                    replace(Route::Watch { id: next }, cx);
                }
            }
            "f" => window.toggle_fullscreen(),
            "escape" if self.panel.is_some() => {
                self.panel = None;
                cx.notify();
            }
            "escape" if window.is_fullscreen() => window.toggle_fullscreen(),
            _ => {}
        }
    }

    /// Opens a panel, or closes it if it is the one showing. Opening one closes the other.
    fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
        if self.panel == Some(Panel::Sources) && self.sources.is_none() {
            self.load_sources(cx);
        }
        self.activity(cx);
        cx.notify();
    }

    /// Asks for every release of this episode or film. It runs in the background: the first
    /// call searches the indexers and takes several seconds.
    fn load_sources(&mut self, cx: &mut Context<Self>) {
        let streamer = cx.global::<Backend>().streamer.clone();
        self.sources = Some(Sources::Loading);
        let id = self.id.clone();
        crate::task::load(
            cx,
            async move {
                let streamer = streamer
                    .get()
                    .await
                    .map_err(|error| format!("Streaming could not start: {error}"))?;
                streamer.plan(&id).await.map(|plan| plan.choices())
            },
            |page, plan, cx| {
                page.sources = Some(match plan {
                    Ok(choices) => {
                        crate::analytics_events::sources_loaded(&page.id, choices.len() as i64);
                        Sources::Ready(choices)
                    }
                    Err(reason) => {
                        crate::analytics_events::sources_failed(&page.id);
                        Sources::Failed(reason)
                    }
                });
                cx.notify();
            },
        );
    }

    /// Puts the subtitles made for the release being played first in each language.
    fn rank_online(&mut self) {
        let Some(release) = &self.release else {
            return;
        };
        for group in &mut self.online {
            subtitles::prefer_release(&mut group.options, release);
        }
    }

    /// Looks for subtitles on the sites. Playback does not wait for this, and when it fails
    /// or finds nothing the menu simply has no online section.
    fn find_subtitles(&mut self, detail: Option<&Detail>, cx: &mut Context<Self>) {
        let (Some(detail), Some(parsed)) = (detail, &self.parsed) else {
            return;
        };
        let query = subtitles::query_for(detail, parsed);
        crate::task::load(
            cx,
            async move { subtitles::find(&query, SUBTITLES_WAIT).await },
            |page, found, cx| {
                if page.offline_subtitles {
                    return;
                }
                page.online = captions::group(found);
                page.rank_online();
                page.online_ready = true;
                cx.notify();
            },
        );
    }

    /// Once the picture is up, starts the subtitles in the language the viewer chose last.
    ///
    /// A track inside the file in that language is used. An online subtitle is used only when
    /// the file has none in it: a track made for this very release is a better fit than one
    /// from the sites, and needs no download. When neither exists, mpv's own choice stands.
    fn start_subtitles(&mut self, cx: &mut Context<Self>) {
        if self.subtitles_started || !self.state.video_ready {
            return;
        }
        let Some(language) = cx
            .global::<Backend>()
            .subtitle_language
            .language()
            .map(str::to_string)
        else {
            self.subtitles_started = true;
            return;
        };
        let embedded: Vec<&SubtitleTrack> = self
            .state
            .subtitle_list
            .iter()
            .filter(|track| !track.external)
            .collect();
        let start = captions::start_with(&language, &embedded, &self.online);
        match start {
            Some(Start::Embedded(id)) => {
                let name = self
                    .state
                    .subtitle_list
                    .iter()
                    .find(|track| track.id == id)
                    .map(captions::track_name)
                    .unwrap_or_default();
                self.subtitles_started = true;
                self.use_embedded(id, &name, cx);
            }
            Some(Start::Online(subtitle)) => {
                let subtitle = subtitle.clone();
                self.subtitles_started = true;
                self.use_online(subtitle, false, cx);
            }
            // The sites may still answer.
            None if !self.online_ready => {}
            None => self.subtitles_started = true,
        }
    }

    fn use_embedded(&mut self, id: i64, name: &str, cx: &mut Context<Self>) {
        if let Some(player) = &self.player {
            player.select_subtitle(Some(id));
        }
        self.online_in_use = None;
        self.say(format!("Subtitles: {name}"), cx);
    }

    /// Downloads an online subtitle and has mpv show it. `remember` is for the viewer's own
    /// choice; the one picked for them at the start does not change what they chose.
    fn use_online(&mut self, subtitle: Subtitle, remember: bool, cx: &mut Context<Self>) {
        let dir = cx.global::<Backend>().subtitles_dir.clone();
        self.online_in_use = Some(subtitle.id.clone());
        if remember {
            crate::analytics_events::subtitle_chosen(&subtitle.lang, &subtitle.provider);
        }
        crate::task::load(
            cx,
            captions::download(dir, subtitle.url.clone()),
            move |page, file, cx| match file {
                Ok(path) => page.show_subtitle_file(&path, &subtitle, remember, cx),
                Err(error) => {
                    tracing::warn!("[subtitles] {}: {error}", subtitle.id);
                    if page.online_in_use.as_deref() == Some(subtitle.id.as_str()) {
                        page.online_in_use = None;
                    }
                    page.say("Couldn't load that subtitle", cx);
                }
            },
        );
    }

    fn show_subtitle_file(
        &mut self,
        path: &Path,
        subtitle: &Subtitle,
        remember: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(player) = self.player.clone() else {
            return;
        };
        // One downloaded track at a time: the last one stays loaded in mpv otherwise, and
        // cycling with the key would walk through all of them.
        for track in self
            .state
            .subtitle_list
            .iter()
            .filter(|track| track.external)
        {
            player.remove_subtitle(track.id);
        }
        player.add_subtitle(&path.to_string_lossy(), &subtitle.language, &subtitle.lang);
        if remember {
            cx.global_mut::<Backend>()
                .subtitle_language
                .set(Some(subtitle.lang.clone()));
        }
        self.say(format!("Subtitles: {}", subtitle.language), cx);
    }

    fn subtitle_action(&mut self, action: SubtitleAction, cx: &mut Context<Self>) {
        match action {
            SubtitleAction::Language(code) => {
                self.language_open =
                    (self.language_open.as_deref() != Some(code.as_str())).then_some(code);
            }
            SubtitleAction::Off => {
                if let Some(player) = &self.player {
                    player.select_subtitle(None);
                }
                self.online_in_use = None;
                // Off is a choice too: the next video does not start with subtitles.
                cx.global_mut::<Backend>().subtitle_language.set(None);
                self.panel = None;
                self.say("Subtitles: Off", cx);
            }
            SubtitleAction::Embedded(id) => {
                let name = self
                    .state
                    .subtitle_list
                    .iter()
                    .find(|track| track.id == id)
                    .map(captions::track_name)
                    .unwrap_or_default();
                self.panel = None;
                self.use_embedded(id, &name, cx);
            }
            SubtitleAction::Online(id) => {
                let found = self
                    .online
                    .iter()
                    .flat_map(|group| &group.options)
                    .find(|option| option.id == id)
                    .cloned();
                if let Some(subtitle) = found {
                    self.panel = None;
                    self.use_online(subtitle, true, cx);
                }
            }
        }
        cx.notify();
    }

    /// "Breaking Bad · S1 E3 · Gray Matter".
    fn title_line(&self) -> String {
        let Some(detail) = &self.detail else {
            return String::new();
        };
        let title = detail.media.title.clone();
        let Some(parsed) = &self.parsed else {
            return title;
        };
        let name = detail
            .episodes
            .iter()
            .find(|e| e.id == self.id)
            .and_then(|e| e.name.clone());
        match (parsed.season, parsed.episode) {
            (Some(season), Some(episode)) => format!(
                "{title} · S{season} E{episode}{}",
                name.map(|n| format!(" · {n}")).unwrap_or_default()
            ),
            (None, Some(episode)) => format!("{title} · Episode {episode}"),
            _ => title,
        }
    }

    fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .child(
                TitleBar::new()
                    .h(px(TOP_BAR))
                    .pl(px(92.))
                    .pr(px(24.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(color(CANVAS).opacity(0.85), 0.),
                        linear_color_stop(color(CANVAS).opacity(0.), 1.),
                    ))
                    .border_color(color(CANVAS).opacity(0.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .w_full()
                            .gap_4()
                            .child(icon_button(
                                "watch-back",
                                IconName::ChevronLeft,
                                |_, _, cx| leave(cx),
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color(TEXT))
                                    .truncate()
                                    .child(self.title_line()),
                            )
                            .child(div().flex_1())
                            .children(self.elsewhere(cx))
                            .children(self.save_button())
                            .child(crate::party::button(cx)),
                    ),
            )
            .on_mouse_move(cx.listener(|page, _, _, cx| page.activity(cx)))
    }

    /// The button that saves what is playing to the library: not offered for what is already a
    /// saved copy.
    fn save_button(&self) -> Option<Stateful<Div>> {
        if self.saved.is_some() {
            return None;
        }
        let id = self.id.clone();
        // The release playing is the one saved, so what is downloaded is what was watched.
        let release = self
            .stream
            .as_ref()
            .map(|stream| stream.selection_id())
            .filter(|hash| !hash.is_empty());
        // A download link is played, not saved: the library keeps torrents.
        if release.as_deref().is_some_and(links::is_link) {
            return None;
        }
        Some(icon_button(
            "watch-save",
            IconName::ArrowDownToLine,
            move |_, _, cx| crate::downloads::choose(id.clone(), release.clone(), cx),
        ))
    }

    /// A guest who is watching something other than what the party is gets a way back to it.
    fn elsewhere(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let party = self.party.read(cx);
        let Some(Item::Video { id, .. }) = party.item().cloned() else {
            return None;
        };
        (party.role() == Role::Guest && id != self.id).then(|| {
            secondary_button("join-party", "Join the party", None, move |_, _, cx| {
                replace(Route::Watch { id: id.clone() }, cx)
            })
        })
    }

    fn controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.state;
        let shown = self.scrubbing.unwrap_or(if state.duration > 0. {
            (state.position / state.duration).clamp(0., 1.) as f32
        } else {
            0.
        });
        let bar = self.bar.clone();
        let remaining = (state.duration - state.position).max(0.);

        let seek = div()
            .id("seek")
            .relative()
            .flex_1()
            .h(px(20.))
            .flex()
            .items_center()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|page, event: &MouseDownEvent, _, cx| {
                    page.scrubbing = Some(page.bar_fraction(event.position.x));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|page, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    page.scrubbing = Some(page.bar_fraction(event.position.x));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|page, _, _, cx| page.finish_scrub(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|page, _, _, cx| page.finish_scrub(cx)),
            )
            .child(
                canvas(move |bounds, _, _| bar.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(color(TEXT).opacity(WASH_3))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(relative(shown))
                            .rounded_full()
                            .bg(color(ACCENT)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(shown))
                    .ml(px(-6.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(color(TEXT)),
            );

        let track = |text: &str| {
            if text.is_empty() {
                None
            } else {
                Some(text.to_string())
            }
        };
        let next = self.neighbour(1);

        div()
            .w_full()
            .px(px(GUTTER))
            .pb_6()
            .pt(px(72.))
            .flex()
            .flex_col()
            .gap_2()
            .bg(linear_gradient(
                0.,
                linear_color_stop(color(CANVAS).opacity(0.92), 0.),
                linear_color_stop(color(CANVAS).opacity(0.), 1.),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(52.))
                            .text_size(px(12.))
                            .text_color(color(TEXT))
                            .child(clock(state.position)),
                    )
                    .child(seek)
                    .child(
                        div()
                            .w(px(52.))
                            .text_size(px(12.))
                            .text_color(color(TEXT_DIM))
                            .child(format!("−{}", clock(remaining))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(icon_button(
                        "pause",
                        if state.paused {
                            IconName::Play
                        } else {
                            IconName::Pause
                        },
                        cx.listener(|page, _, _, cx| page.toggle_pause(cx)),
                    ))
                    .child(icon_button(
                        "back-10",
                        IconName::RotateCcw,
                        cx.listener(|page, _, _, cx| page.seek_by(-10., cx)),
                    ))
                    .child(icon_button(
                        "forward-10",
                        IconName::RotateCw,
                        cx.listener(|page, _, _, cx| page.seek_by(10., cx)),
                    ))
                    .child(control_button(
                        "mute",
                        if state.muted || state.volume < 1. {
                            IconName::VolumeX
                        } else {
                            IconName::Volume2
                        },
                        Some(if state.muted {
                            "Muted".to_string()
                        } else {
                            format!("{}%", state.volume as u32)
                        }),
                        cx.listener(|page, _, _, cx| page.with_player(cx, Player::toggle_mute)),
                    ))
                    .child(div().flex_1())
                    .child(control_button(
                        "subtitles",
                        IconName::Captions,
                        Some(state.subtitle.clone()),
                        cx.listener(|page, _, _, cx| page.toggle_panel(Panel::Subtitles, cx)),
                    ))
                    .when(state.audio_tracks > 1, |row| {
                        row.child(control_button(
                            "audio",
                            IconName::Languages,
                            track(&state.audio),
                            cx.listener(|page, _, _, cx| page.with_player(cx, Player::cycle_audio)),
                        ))
                    })
                    .when(!self.guest, |row| {
                        row.child(icon_button(
                            "sources",
                            IconName::Layers,
                            cx.listener(|page, _, _, cx| page.toggle_panel(Panel::Sources, cx)),
                        ))
                    })
                    .when(self.episodes.is_some() && !self.guest, |row| {
                        row.child(icon_button(
                            "episodes",
                            IconName::List,
                            cx.listener(|page, _, _, cx| page.toggle_panel(Panel::Episodes, cx)),
                        ))
                    })
                    .children(next.map(|id| {
                        icon_button("next", IconName::SkipForward, move |_, _, cx| {
                            replace(Route::Watch { id: id.clone() }, cx)
                        })
                    }))
                    .child(icon_button(
                        "fullscreen",
                        IconName::Maximize,
                        |_, window, _| window.toggle_fullscreen(),
                    )),
            )
    }

    /// The card that offers the next episode as this one runs out.
    fn next_card(&self) -> Option<impl IntoElement> {
        let next = self.neighbour(1)?;
        let remaining = self.state.duration - self.state.position;
        if self.state.duration <= 0. || remaining > NEXT_OFFER || self.state.ended {
            return None;
        }
        Some(
            div()
                .occlude()
                .absolute()
                .right(px(GUTTER))
                .bottom(px(150.))
                .flex()
                .items_center()
                .gap_4()
                .px_4()
                .py_3()
                .rounded(px(radius::PANEL))
                .bg(color(SURFACE).opacity(0.95))
                .border_1()
                .border_color(color(LINE))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color(TEXT))
                        .child("Next episode"),
                )
                .child(secondary_button(
                    "next-now",
                    "Play now",
                    Some(IconName::SkipForward),
                    move |_, _, cx| replace(Route::Watch { id: next.clone() }, cx),
                )),
        )
    }

    /// The panel on the right, if one is open.
    fn side_panel(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let panel = self.panel?;
        let page = cx.entity();
        let close = cx.listener(|page, _, _, cx| {
            page.panel = None;
            cx.notify();
        });
        Some(match panel {
            Panel::Episodes => {
                let list = self.episodes.clone().filter(|_| !self.guest)?;
                panels::shell("Episodes", close, list)
            }
            Panel::Sources => {
                let view = match &self.sources {
                    None | Some(Sources::Loading) => SourcesView::Loading,
                    Some(Sources::Failed(reason)) => SourcesView::Failed(reason),
                    Some(Sources::Ready(choices)) => SourcesView::Ready(choices),
                };
                let playing = self.stream.as_ref().map(|stream| stream.info_hash.as_str());
                let act = Rc::new(move |action: SourceAction, cx: &mut App| {
                    page.update(cx, |page, cx| match action {
                        SourceAction::Pick(info_hash) => page.play_release(info_hash, cx),
                        SourceAction::Retry => {
                            page.load_sources(cx);
                            cx.notify();
                        }
                    })
                });
                panels::shell(
                    "Sources",
                    close,
                    panels::sources_body(view, playing, "Playing", act),
                )
            }
            Panel::Subtitles => {
                let on_screen = self.state.sid.is_some_and(|sid| {
                    self.state
                        .subtitle_list
                        .iter()
                        .any(|track| track.id == sid && track.external)
                });
                let menu = SubtitleMenu {
                    selected: self.state.sid,
                    embedded: self
                        .state
                        .subtitle_list
                        .iter()
                        .filter(|track| !track.external)
                        .collect(),
                    online: &self.online,
                    online_in_use: self.online_in_use.as_deref().filter(|_| on_screen),
                    expanded: self.language_open.as_deref(),
                };
                let act = Rc::new(move |action: SubtitleAction, cx: &mut App| {
                    page.update(cx, |page, cx| page.subtitle_action(action, cx))
                });
                panels::shell("Subtitles", close, panels::subtitles_body(menu, act))
            }
        })
    }

    /// What fills the window: a status while looking, the picture while playing.
    fn screen(&self, cx: &mut Context<Self>) -> Div {
        let frame = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // The picture needs true black around it; the status screens are title cards on the canvas.
            .bg(if matches!(self.phase, Phase::Playing) {
                rgb(0x000000).into()
            } else {
                color(CANVAS)
            });
        match &self.phase {
            Phase::Resolving => frame
                .flex()
                .items_center()
                .justify_center()
                .child(state_card(
                    None,
                    "Finding the best source",
                    "This can take up to a minute.",
                    false,
                    vec![Spinner::new().into_any_element()],
                )),
            Phase::Unavailable(reason) => {
                let previous = self.neighbour(-1);
                let next = self.neighbour(1);
                // Trying the same source again rarely helps, so a different one leads; the episodes
                // either side are plain text.
                let mut actions = if self.guest {
                    // A guest plays what the host plays: another source would be out of step.
                    vec![
                        primary_button(
                            "retry",
                            "Try again",
                            None,
                            cx.listener(|page, _, _, cx| page.start(true, cx)),
                        )
                        .into_any_element(),
                        secondary_button(
                            "leave-party",
                            "Leave the party",
                            None,
                            cx.listener(|page, _, _, cx| {
                                page.party.update(cx, |party, cx| party.leave(cx))
                            }),
                        )
                        .into_any_element(),
                    ]
                } else if self.wanted.is_some() {
                    // A release that was asked for is not replaced behind the viewer's back, so
                    // the next best is one click away.
                    vec![
                        primary_button(
                            "next-best",
                            "Try the next best source",
                            None,
                            cx.listener(|page, _, _, cx| page.skip_wanted(cx)),
                        )
                        .into_any_element(),
                        secondary_button(
                            "choose-source",
                            "Choose another source",
                            None,
                            cx.listener(|page, _, _, cx| page.toggle_panel(Panel::Sources, cx)),
                        )
                        .into_any_element(),
                    ]
                } else {
                    vec![
                        primary_button(
                            "choose-source",
                            "Choose another source",
                            None,
                            cx.listener(|page, _, _, cx| page.toggle_panel(Panel::Sources, cx)),
                        )
                        .into_any_element(),
                        secondary_button(
                            "retry",
                            "Try again",
                            None,
                            cx.listener(|page, _, _, cx| page.start(true, cx)),
                        )
                        .into_any_element(),
                    ]
                };
                if let Some(id) = previous {
                    actions.push(
                        ghost_button("try-previous", "Previous episode", move |_, _, cx| {
                            replace(Route::Watch { id: id.clone() }, cx)
                        })
                        .into_any_element(),
                    );
                }
                if let Some(id) = next {
                    actions.push(
                        ghost_button("try-next", "Next episode", move |_, _, cx| {
                            replace(Route::Watch { id: id.clone() }, cx)
                        })
                        .into_any_element(),
                    );
                }
                frame
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(state_card(
                        Some("No signal"),
                        "Nothing playable yet",
                        reason.clone(),
                        true,
                        actions,
                    ))
            }
            Phase::Playing => {
                let waiting = self.state.buffering || !self.state.video_ready;
                let host_choosing = if self.guest {
                    self.party
                        .read(cx)
                        .target()
                        .and_then(|target| target.playback.choosing.clone())
                } else {
                    None
                };
                frame
                    .children(self.video.clone())
                    .child(
                        div()
                            .id("surface")
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .on_click(cx.listener(|page, event: &ClickEvent, _, cx| {
                                page.clicked_picture(event.click_count(), cx)
                            }))
                            .on_double_click(|_, window, _| window.toggle_fullscreen()),
                    )
                    .children(waiting.then(|| {
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(Spinner::new())
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color(TEXT))
                                    .child(if self.state.video_ready {
                                        "Buffering"
                                    } else {
                                        "Starting"
                                    }),
                            )
                            .children(self.transfer.map(|transfer| {
                                div()
                                    .text_size(px(12.))
                                    .text_color(color(TEXT_DIM))
                                    .child(transfer_line(&transfer))
                            }))
                    }))
                    .children(host_choosing.map(|what| {
                        // The picture is paused for everyone: this says why.
                        let title = match what.as_str() {
                            "episode" => "Choosing an episode",
                            "subtitles" => "Choosing subtitles",
                            "finding" => "Finding a source",
                            _ => "Choosing a source",
                        };
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(color(CANVAS).opacity(0.94))
                            .child(state_card(
                                Some("The host"),
                                title,
                                "Playback is paused for everyone until they are done.",
                                false,
                                Vec::new(),
                            ))
                    }))
            }
        }
    }
}

/// Back to where the viewer came from: the title page of what is playing.
fn leave(cx: &mut App) {
    crate::route::go_back(cx);
}

impl Render for WatchPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keys go to this page. When nothing has focus (at the start, or after the search
        // palette closed and took its input with it) it takes focus back.
        if !self.took_focus {
            window.focus(&self.focus, cx);
            self.took_focus = true;
        }
        let viewport = window.viewport_size();
        // Frames are rendered no larger than the picture is shown.
        if let Some(player) = &self.player {
            let width = viewport.width.min(px(MAX_WIDTH as f32));
            player.set_frame_size(
                f32::from(width) as u32,
                f32::from(width * (viewport.height / viewport.width)) as u32,
            );
        }

        let visible = self.controls_visible;
        let playing = matches!(self.phase, Phase::Playing);
        let fade = |element: Div, id: &'static str| {
            element
                .when(!visible, |element| element.invisible())
                .with_animation(
                    SharedString::from(format!("{id}-{visible}")),
                    Animation::new(Duration::from_millis(250)).with_easing(ease_out_quint()),
                    move |element, progress| {
                        element.opacity(if visible { progress } else { 1. - progress })
                    },
                )
        };

        div()
            .id("watch")
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .overflow_hidden()
            .bg(rgb(0x000000))
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|page, event: &KeyDownEvent, window, cx| {
                    page.on_key(event, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|page, _, _, cx| page.activity(cx)))
            .child(self.screen(cx))
            .child(fade(
                div()
                    .when(visible, |bar| bar.occlude())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .child(self.top_bar(cx)),
                "top",
            ))
            .when(playing, |page| {
                page.child(fade(
                    div()
                        .when(visible, |bar| bar.occlude())
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .child(self.controls(cx)),
                    "controls",
                ))
                .children(self.next_card())
            })
            .children(self.message.as_ref().map(|(text, _)| {
                div()
                    .absolute()
                    .top(px(96.))
                    .left_0()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .rounded_full()
                            .bg(color(CANVAS).opacity(0.8))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(TEXT))
                            .child(text.clone()),
                    )
            }))
            .children(self.side_panel(cx))
            .when(self.detail.is_none() && !playing, |page| {
                page.child(
                    div()
                        .absolute()
                        .bottom(px(24.))
                        .left(px(GUTTER))
                        .child(skeleton(px(160.), px(10.))),
                )
            })
    }
}

/// A download link, played by the player itself. It has no torrent, like a saved copy.
async fn link_resolution(id: &str, only: Option<&str>, skip: &[String]) -> Option<Resolution> {
    let link = links::first(id, only, skip).await?;
    Some(Resolution::Ready {
        url: link.url,
        release: link.title,
        stream: StreamId {
            info_hash: String::new(),
            file_index: 0,
            selection: Some(link.id),
        },
    })
}

fn chosen_plan(plan: &Plan, selection: &str) -> Option<Plan> {
    akidev_core::model::Release::parse_selection_id(selection)
        .and_then(|(hash, file_idx)| plan.only_selected(&hash, file_idx))
}

/// Legacy hash-only choices keep their old saved-copy behavior; a scoped choice must name the
/// same actual file that was downloaded.
fn saved_file_matches(selected: Option<usize>, saved: Option<u32>) -> bool {
    selected.is_none_or(|wanted| saved.map(|index| index as usize) == Some(wanted))
}

/// "3.1 MB/s · 22 peers".
fn transfer_line(transfer: &StreamStats) -> String {
    let megabytes = transfer.bytes_per_second as f64 / 1_000_000.;
    format!("{megabytes:.1} MB/s · {} peers", transfer.peers)
}

/// Playing, or about to: finding a source and buffering count, a pause and the end do not.
fn is_playing(phase: &Phase, state: &PlayerState) -> bool {
    match phase {
        Phase::Resolving => true,
        Phase::Playing => !state.paused && !state.ended,
        Phase::Unavailable(_) => false,
    }
}

/// 3725 seconds as "1:02:05".
fn clock(seconds: f64) -> String {
    let total = seconds.max(0.) as u64;
    let (hours, minutes, seconds) = (total / 3600, total % 3600 / 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Phase, Plan, PlayerState, StreamStats, chosen_plan, clock, is_playing, saved_file_matches,
        transfer_line,
    };
    use akidev_core::model::Media;

    #[test]
    fn describes_a_transfer() {
        let transfer = StreamStats {
            downloaded_bytes: 0,
            bytes_per_second: 3_140_000,
            peers: 22,
        };
        assert_eq!(transfer_line(&transfer), "3.1 MB/s · 22 peers");
    }

    #[test]
    fn file_scoped_picker_and_party_identity_are_distinct() {
        use akidev_core::media_id;
        use akidev_core::model::{Detail, Kind, Release};
        let release = |file_idx| Release {
            title: format!("Show S01E01 1080p file {file_idx}"),
            info_hash: "a".repeat(40),
            file_idx: Some(file_idx),
            magnet: String::new(),
            size_bytes: None,
            seeders: Some(1),
            source: "test".into(),
            sources: vec!["test".into()],
        };
        let plan = Plan {
            id: "series-1-s1e1".into(),
            parsed: media_id::parse("series-1-s1e1").unwrap(),
            detail: Detail {
                media: Media {
                    id: "series-1".into(),
                    kind: Kind::Series,
                    title: "Show".into(),
                    title_variants: Vec::new(),
                    poster: None,
                    banner: None,
                    description: None,
                    format: None,
                    year: None,
                    episodes: None,
                    runtime_minutes: None,
                    status: None,
                    score: None,
                    popularity: 0,
                    genres: Vec::new(),
                    is_adult: false,
                    next_episode: None,
                    release_date: None,
                },
                studios: Vec::new(),
                trailer: None,
                episodes: Vec::new(),
                cast: Vec::new(),
                related: Vec::new(),
                recommended: Vec::new(),
                imdb_id: None,
                tvdb_id: None,
                country: None,
                language: None,
                title_ambiguous: false,
            },
            terms: Vec::new(),
            source_reports: Vec::new(),
            ranked: vec![release(0), release(1)],
            extra: Vec::new(),
            live: None,
        };
        let chosen = chosen_plan(&plan, &format!("{}:1", "a".repeat(40))).unwrap();
        assert_eq!(chosen.ranked, vec![release(1)]);
        assert!(chosen_plan(&plan, &format!("{}:2", "a".repeat(40))).is_none());
        let stream = akidev_core::stream::StreamId {
            info_hash: "a".repeat(40),
            file_index: 1,
            selection: Some(chosen.ranked[0].selection_id()),
        };
        assert_eq!(stream.selection_id(), format!("{}:1", "a".repeat(40)));
        let legacy = akidev_core::stream::StreamId {
            selection: None,
            ..stream
        };
        assert_eq!(legacy.selection_id(), "a".repeat(40));
    }

    #[test]
    fn legacy_saved_copies_still_match_while_scoped_choices_require_the_same_file() {
        assert!(saved_file_matches(None, Some(3)));
        assert!(saved_file_matches(None, None));
        assert!(saved_file_matches(Some(3), Some(3)));
        assert!(!saved_file_matches(Some(3), Some(2)));
        assert!(!saved_file_matches(Some(3), None));
    }

    #[test]
    fn a_pause_the_end_and_a_failure_are_not_playing() {
        let playing = PlayerState::default();
        let with = |change: fn(&mut PlayerState)| {
            let mut state = PlayerState::default();
            change(&mut state);
            state
        };
        assert!(is_playing(&Phase::Playing, &playing));
        assert!(is_playing(
            &Phase::Playing,
            &with(|state| state.buffering = true)
        ));
        assert!(is_playing(&Phase::Resolving, &playing));
        assert!(!is_playing(
            &Phase::Playing,
            &with(|state| state.paused = true)
        ));
        assert!(!is_playing(
            &Phase::Playing,
            &with(|state| state.ended = true)
        ));
        assert!(!is_playing(&Phase::Unavailable(String::new()), &playing));
    }

    #[test]
    fn formats_a_position() {
        assert_eq!(clock(0.), "0:00");
        assert_eq!(clock(65.4), "1:05");
        assert_eq!(clock(3725.), "1:02:05");
        assert_eq!(clock(-3.), "0:00");
    }
}
