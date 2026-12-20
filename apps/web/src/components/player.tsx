"use client";

import { Captions, ChevronLeft, Keyboard, Layers, List, Maximize, Minimize, Pause, PictureInPicture2, Play, RotateCcw, RotateCw, SkipForward, Volume2, VolumeX } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";

import type { Choosing } from "@/lib/party/protocol";
import { DAILY_LIMIT_MESSAGE, explainFailure, SLOW_START_MESSAGE } from "@/lib/play";
import { events } from "@/lib/analytics-events";
import { keepScreenOn, lockLandscape } from "@/lib/screen";
import { PlaybackTelemetry, type PlaybackOutcome } from "@/lib/playback-telemetry";
import { readSound, readSpeed, stepSpeed, writeSound, writeSpeed } from "@/lib/player-settings";
import {
  IN_STEP,
  DEFAULT_STYLE,
  cueAttributes,
  fileTime,
  optionForChoice,
  preferRelease,
  readChoice,
  readStyle,
  readTiming,
  retimeCues,
  twoPoint,
  writeChoice,
  writeStyle,
  writeTiming,
  type CueStyle,
  type SyncPoint,
  type Timing,
} from "@/lib/subtitles";
import { cn, finite } from "@/lib/utils";
import { useParty } from "@/providers/party";
import type { SubtitleOption } from "@/types/media";

import { Button, IconButton } from "./button";
import CaptionsMenu from "./captions-menu";
import PartyButton from "./party";
import { usePartyPlayback } from "./player-party";
import DesktopHint from "./desktop-hint";
import { Shortcuts, SpeedMenu } from "./player-panels";
import { NextOffer, Timeline } from "./player-timeline";
import { SidePanel } from "./side-panel";
import { Spinner, StateCard } from "./states";
import { SubtitleTools } from "./subtitle-tools";

/** How long the controls stay after the last movement. */
const IDLE_FOR = 3000;
/** How often the position is reported. */
const REPORT_EVERY = 5000;
/** How long a version may try to play without showing a picture before the page moves on from it. */
const NO_PICTURE_AFTER = 45_000;
/** Seconds of a moving clock with no new frame before the picture is restarted. */
const PICTURE_STUCK_SECONDS = 3;
/** How long a click waits to see whether it is the first of a double click. */
const DOUBLE_CLICK = 250;
/** How far the captions rise to stay clear of the control bar while it is showing. */
const CUES_LIFT = "5.5rem";

/**
 * Whether this video is showing a picture. The first-frame callback says so, but it does not run in
 * a hidden tab, so a video that has data to play and has moved past 0 counts too. A version that is
 * showing a picture must never be given up for being slow or for a late error.
 */
function showsPicture(element: HTMLVideoElement | null, firstFrameSeen: boolean): boolean {
  return firstFrameSeen || (element !== null && element.readyState >= 3 && element.currentTime > 0);
}

const CHOOSING: Record<Choosing, string> = {
  source: "Choosing a version",
  episode: "Choosing an episode",
  subtitles: "Choosing subtitles",
  finding: "Finding a source",
};
type Panel = "episodes" | "sources" | "subtitles" | "speed" | "shortcuts";
const NO_SUBTITLES: SubtitleOption[] = [];

type Props = {
  /** The media id of what is playing, which a watch party names it by. */
  mediaId: string;
  /** The playable URL returned by the API. */
  src: string;
  /** "hls" when the API had to convert the container, "file" when the browser plays it directly. */
  streamType: string | null;
  /** The subtitle files the API found; empty when there are none. */
  subtitles?: SubtitleOption[];
  /** The name of the release being played, so the subtitles made for it are offered first. */
  release?: string | null;
  /** The bare-hash or file-scoped release id, which a watch party names for the same file. */
  releaseId?: string | null;
  /** Still looking for them, so the captions button says so instead of "none". */
  subtitlesLoading?: boolean;
  /** The line in the top bar: title, episode, name. */
  title: string;
  /** Where to start, in seconds, when the viewer left part way. */
  startAt: number | null;
  onBack: () => void;
  /** `unplayable` is a file this browser cannot decode, as opposed to a stream that failed. */
  onError: (message: string, unplayable?: boolean) => void;
  /** Why it stopped, shown in the middle of the picture, with a way to carry on when there is one. */
  failure?: { message: string; retry?: { label: string; run: () => void } };
  /** A quiet line under the top bar that goes by itself, such as "Playing the best one". */
  note?: string | null;
  /** Called once, the first time the picture is actually playing. */
  onStarted?: () => void;
  /** Reported every few seconds and when playback pauses, so the home page can offer to carry on. */
  onProgress: (position: number, duration: number) => void;
  /** Absent for a film or the last episode. */
  onNext?: () => void;
  /** The episode list, shown in a side panel from the list button. Absent for a film. */
  episodes?: ReactNode;
  /**
   * The source list, shown in a side panel from the sources button. It is given where playback is
   * now (so a different release can resume there) and a way to close the panel.
   */
  sources?: (controls: { position: () => number; close: () => void }) => ReactNode;
};

/**
 * The picture and its controls, over the whole window: a top bar with the way back, a bottom
 * bar with the transport, and an episode panel at the side. Everything but the picture fades
 * out while the pointer is still.
 *
 * Two source kinds need genuinely different handling, decided from what the API reported:
 *   hls   the container is not one a browser can play (an MKV release), so the API serves an
 *         HLS playlist. Chrome and Firefox need hls.js; Safari plays it natively.
 *   file  bytes the browser plays on its own, set as the element's src.
 */
export default function Player({
  mediaId,
  src,
  streamType,
  subtitles: listed = NO_SUBTITLES,
  release = null,
  releaseId = null,
  subtitlesLoading = false,
  title,
  startAt,
  onBack,
  onError,
  failure,
  note,
  onStarted,
  onProgress,
  onNext,
  episodes,
  sources,
}: Props) {
  const video = useRef<HTMLVideoElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const idle = useRef<ReturnType<typeof setTimeout> | null>(null);
  const resumed = useRef(false);
  /** Where to jump to once the file (or, for HLS, the conversion) has reached it. */
  const pendingStart = useRef<number | null>(null);

  const subtitles = useMemo(() => preferRelease(listed, release), [listed, release]);
  /** How the viewer has moved the subtitles in time, and the cue times the file came with. */
  const [timing, setTiming] = useState<Timing>(IN_STEP);
  /** The same, for the key handlers: a key held down repeats faster than the page is drawn. */
  const timingNow = useRef<Timing>(IN_STEP);
  const originals = useRef(new WeakMap<object, [number, number]>());
  /** The places marked as in step, for a file that drifts: two of them fix it. */
  const marks = useRef<SyncPoint[]>([]);
  const [marked, setMarked] = useState(0);
  const [cueStyle, setCueStyle] = useState<CueStyle>(DEFAULT_STYLE);

  const [ready, setReady] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [volume, setVolume] = useState(1);
  const [muted, setMuted] = useState(false);
  const [speed, setSpeed] = useState(1);
  // What the viewer kept is read once the page is on screen: the server cannot know it, and a
  // different first draw would not match the page it sent.
  const [restored, setRestored] = useState(false);
  useEffect(() => {
    const sound = readSound();
    setVolume(sound.volume);
    setMuted(sound.muted);
    setSpeed(readSpeed());
    setCueStyle(readStyle());
    setRestored(true);
  }, []);
  const [canPip, setCanPip] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [visible, setVisible] = useState(true);
  const [panel, setPanel] = useState<Panel | null>(null);
  // What a host has open tells its party to wait: guests pause and say so.
  const choosing: Choosing | null = panel === "sources" ? "source" : panel === "episodes" ? "episode" : panel === "subtitles" ? "subtitles" : null;
  const [message, setMessage] = useState<string | null>(null);
  /** The subtitle file showing; null is off. */
  const [active, setActive] = useState<SubtitleOption | null>(null);
  /** Set once the viewer's remembered language has been looked at, or they have chosen themselves. */
  const decided = useRef(false);

  const isHls = streamType === "hls";

  const party = useParty();
  const { publish, report, hold, held, blocked, tapToPlay, hostChoosing } = usePartyPlayback({ video, mediaId, releaseId, startAt, choosing });

  // Callbacks are held in refs so a caller passing inline functions cannot tear down and
  // rebuild the stream on every render.
  const callbacks = useRef({ onError, onStarted, onProgress, onNext });
const started = useRef(false);
  // A party plays as one, so a pause here would pause everyone: the picture is only restarted when playing alone.
  const alone = useRef(true);
  const endTelemetry = useRef<(outcome: PlaybackOutcome) => void>(() => {});

  useEffect(() => {
    const element = video.current;
    if (!element || !src) return;
    const session = new PlaybackTelemetry(performance.now());
    started.current = false;
    let waiting = false;
    let frameCallback: number | null = null;
    let fallbackPosition = element.currentTime;
    let framesBefore = 0;
    let stuckSeconds = 0;
    let restarted = false;
    const sample = () => {
      let lead = 0;
      for (let i = 0; i < element.buffered.length; i++) {
        if (element.buffered.start(i) <= element.currentTime && element.buffered.end(i) >= element.currentTime) {
          lead = element.buffered.end(i) - element.currentTime;
          break;
        }
      }
      session.sample({ now: performance.now(), position: element.currentTime, paused: element.paused,
        seeking: element.seeking || pendingStart.current !== null, waiting, ended: element.ended, bufferedLead: lead });
    };
    const finish = (outcome: PlaybackOutcome) => {
      sample();
      const properties = session.finish(outcome);
if (properties) {
        const { outcome: ended, ...numbers } = properties;
        events.playbackEnded({ streamType: isHls ? "hls" : "file", outcome: String(ended), metrics: numbers as Record<string, number> });
        if (outcome === "failed") events.playbackFailed({ stage: "player", streamType: isHls ? "hls" : "file", mediaError: element.error?.code ?? null });
      }
    };
    endTelemetry.current = finish;
    const rendered = () => {
      if (element.seeking || pendingStart.current !== null || element.paused) return;
      if (session.frame(performance.now())) {
        started.current = true;
        events.playbackStarted({ streamType: isHls ? "hls" : "file", frameMeasurement: "video_frame_callback" });
        callbacks.current.onStarted?.();
      }
    };
    const onFrame = () => {
      rendered();
      if (!started.current) frameCallback = element.requestVideoFrameCallback(onFrame);
    };
    const onWaiting = () => { sample(); waiting = true; sample(); };
    const onPlaying = () => { waiting = false; sample(); };
    const onReset = () => { sample(); waiting = false; fallbackPosition = element.currentTime; };
    const onEnded = () => finish("ended");
    const onError = () => finish("failed");
    const onPageHide = () => finish("left");
    element.addEventListener("waiting", onWaiting);
    element.addEventListener("playing", onPlaying);
    element.addEventListener("pause", onReset);
    element.addEventListener("seeking", onReset);
    element.addEventListener("ended", onEnded);
    element.addEventListener("error", onError);
    window.addEventListener("pagehide", onPageHide);
    if (typeof element.requestVideoFrameCallback === "function") frameCallback = element.requestVideoFrameCallback(onFrame);
    const timer = setInterval(() => {
      // Older browsers: require an advancing decoded picture, not merely the `playing` event.
      if (typeof element.requestVideoFrameCallback !== "function" && element.readyState >= 2 && !element.paused && !element.seeking && pendingStart.current === null && element.currentTime > fallbackPosition) {
        if (session.frame(performance.now())) {
          started.current = true;
          events.playbackStarted({ streamType: isHls ? "hls" : "file", frameMeasurement: "advancing_picture_fallback" });
          callbacks.current.onStarted?.();
        }
      }
      if (!restarted && alone.current) {
        // A phone's browser can keep playing the sound and the clock with no picture on screen until
        // the viewer pauses and plays again. The tell is time moving while no new frame is decoded.
        const frames = element.getVideoPlaybackQuality?.().totalVideoFrames;
        const moving = !element.paused && !element.seeking && !waiting && !document.hidden && element.readyState >= 3 && element.currentTime > fallbackPosition + 0.2;
        stuckSeconds = moving && frames !== undefined && frames === framesBefore ? stuckSeconds + 1 : 0;
        framesBefore = frames ?? 0;
        if (stuckSeconds >= PICTURE_STUCK_SECONDS) {
          restarted = true;
          events.playbackPictureRestarted({ streamType: isHls ? "hls" : "file" });
          element.pause();
          element.play().catch(() => {});
        }
      }
      fallbackPosition = element.currentTime;
      sample();
    }, 1000);
    // Before its first bytes arrive the video is paused too, so only a video that has loaded and is
    // paused (a held guest, or a browser that blocked autoplay) is not a version that failed. One
    // still going to its resume point is slow, not failed.
    const noPicture = setTimeout(() => {
      if (showsPicture(element, started.current) || document.hidden || pendingStart.current !== null || (element.readyState >= 1 && element.paused)) return;
      finish("failed");
      callbacks.current.onError(SLOW_START_MESSAGE, true);
    }, NO_PICTURE_AFTER);
    return () => {
      finish("left");
      clearInterval(timer);
      clearTimeout(noPicture);
      if (frameCallback !== null) element.cancelVideoFrameCallback(frameCallback);
      element.removeEventListener("waiting", onWaiting);
      element.removeEventListener("playing", onPlaying);
      element.removeEventListener("pause", onReset);
      element.removeEventListener("seeking", onReset);
      element.removeEventListener("ended", onEnded);
      element.removeEventListener("error", onError);
      window.removeEventListener("pagehide", onPageHide);
if (endTelemetry.current === finish) endTelemetry.current = () => {};
    };
  }, [src, isHls, startAt]);
  useEffect(() => {
    callbacks.current = { onError, onStarted, onProgress, onNext };
    alone.current = party.role === "none";
  });

  useEffect(() => {
    const element = video.current;
    if (!element || !src) return undefined;
    let cancelled = false;
    resumed.current = false;
    pendingStart.current = startAt;
    setReady(false);

    // A conversion is made as the viewer watches, so a resume deep into the file has to wait until
    // it has got there. The server is told where the viewer means to start, so it runs that far.
    const seekWhenReachable = setInterval(() => {
      const wanted = pendingStart.current;
      if (wanted === null) return;
      const ranges = element.seekable;
      const reachable = ranges.length > 0 ? ranges.end(ranges.length - 1) : 0;
      if (reachable > wanted + 1) {
        element.currentTime = wanted;
        pendingStart.current = null;
      }
    }, 500);

    const plain = () => {
      element.src = src;
      return () => {
        element.removeAttribute("src");
        element.load();
      };
    };

    // hls.js is loaded only for a stream that needs it. A file a browser plays as it is, which is
    // most films, never downloads its 150KB.
    let stop: (() => void) | null = null;
    const attach = async () => {
      if (!isHls) {
        stop = plain();
        return;
      }
      const { default: Hls } = await import("hls.js");
      if (cancelled) return;
      // Safari plays HLS natively, and on iOS MediaSource is unavailable.
      if (!Hls.isSupported()) {
        stop = plain();
        return;
      }

      // A playlist that is still growing counts as live, and a live player starts near its end.
      // This one starts at the beginning, whatever the conversion has got to.
      const hls = new Hls({
        enableWorker: true,
        maxBufferLength: 30,
        // Played video is let go after this long, or a long film keeps all of it in memory.
        backBufferLength: 90,
        startPosition: 0,
      });
      hls.on(Hls.Events.MANIFEST_PARSED, () => {
        if (!cancelled) setReady(true);
      });
      hls.on(Hls.Events.ERROR, (_event, data) => {
        // Only a fatal error means playback has stopped; hls.js recovers from the rest.
if (cancelled || !data.fatal) return;
        // A manifest that will not load cannot be fixed by loading it again: the usual cause
        // is an expired session, which answers 404 every time.
        if (data.response?.code === 429) {
          // Loading again would only be refused again, until tomorrow.
hls.destroy();
          endTelemetry.current("failed");
          callbacks.current.onError(DAILY_LIMIT_MESSAGE);
        } else if (data.details === Hls.ErrorDetails.MANIFEST_LOAD_ERROR) {
hls.destroy();
          endTelemetry.current("failed");
          // Before any picture this is a version that could not be prepared, so the page may move on
          // from it. After a picture it is an expired or broken stream, and the viewer is told.
          callbacks.current.onError("This stream has expired. Reload the episode to start it again.", !showsPicture(element, started.current));
        } else if (data.type === Hls.ErrorTypes.NETWORK_ERROR) hls.startLoad();
        else if (data.type === Hls.ErrorTypes.MEDIA_ERROR) hls.recoverMediaError();
        else {
hls.destroy();
          endTelemetry.current("failed");
          callbacks.current.onError("Playback failed. Reload the episode to try again.", !showsPicture(element, started.current));
        }
      });
      hls.loadSource(src);
      hls.attachMedia(element);
      stop = () => hls.destroy();
    };
void attach().catch(() => {
      if (cancelled) return;
      endTelemetry.current("failed");
      callbacks.current.onError("Playback could not be started.");
    });

    return () => {
      cancelled = true;
      clearInterval(seekWhenReachable);
      stop?.();
    };
  }, [src, isHls, startAt]);

  const say = useCallback((text: string) => {
    setMessage(text);
    window.setTimeout(() => setMessage((current) => (current === text ? null : current)), 1400);
  }, []);

  const choose = useCallback(
    (option: SubtitleOption | null) => {
      decided.current = true;
      setActive(option);
      writeChoice(option?.lang ?? "off");
      events.subtitlesChanged({ language: option?.lang ?? "off" });
      say(option ? `Subtitles: ${option.language}` : "Subtitles off");
    },
    [say],
  );

  // The list can arrive after the picture has started. The language the viewer last chose is
  // switched on once, when it is offered here; after that only they change it.
  useEffect(() => {
    if (decided.current || subtitles.length === 0) return;
    decided.current = true;
    const option = optionForChoice(subtitles, readChoice());
    if (option) {
      setActive(option);
      say(`Subtitles: ${option.language}`);
    }
  }, [subtitles, say]);

  // A <track> added after the element exists is not in `textTracks` until the next tick, and a
  // track nobody switched on stays hidden, so the one chosen is found by its id and shown.
  useEffect(() => {
    const element = video.current;
    if (!element) return undefined;
    const apply = () => {
      for (let index = 0; index < element.textTracks.length; index += 1) {
        const track = element.textTracks[index];
        track.mode = active && track.id === active.id ? "showing" : "disabled";
      }
    };
    const timer = window.setTimeout(apply, 0);
    element.textTracks.addEventListener("addtrack", apply);
    return () => {
      window.clearTimeout(timer);
      element.textTracks.removeEventListener("addtrack", apply);
    };
  }, [active]);

  // A file made for another cut of the film runs early or late, or drifts. z and x move it a tenth
  // of a second; the subtitle panel has a step, a frame-rate fix and two marked points. The cues are
  // moved where they are, so it needs no new file, and a track loaded later is moved when it loads.
  const applyTiming = useCallback(() => {
    const track = active ? Array.from(video.current?.textTracks ?? []).find((t) => t.id === active.id) : undefined;
    if (track?.cues) retimeCues(Array.from(track.cues), originals.current, timing);
  }, [active, timing]);
  useEffect(applyTiming, [applyTiming]);
  // React does not pass on a track's load event, so the cues of a file that arrives later are
  // retimed from here.
  useEffect(() => {
    const track = video.current?.querySelector("track");
    track?.addEventListener("load", applyTiming);
    return () => track?.removeEventListener("load", applyTiming);
  }, [applyTiming]);

  // Each subtitle file keeps its own timing.
  useEffect(() => {
    timingNow.current = active ? readTiming(active.id) : IN_STEP;
    setTiming(timingNow.current);
    marks.current = [];
    setMarked(0);
  }, [active]);

  const changeTiming = useCallback(
    (next: Timing, kind: "nudge" | "rate_fix" | "two_point" | "reset") => {
      timingNow.current = next;
      setTiming(next);
      if (active) writeTiming(active.id, next);
      events.subtitlesAdjusted({ kind });
    },
    [active],
  );

  const shiftSubtitles = useCallback(
    (delta: number) => {
      const shift = Math.round((timingNow.current.shift + delta) * 10) / 10;
      changeTiming({ ...timingNow.current, shift }, "nudge");
      say(shift === 0 ? "Subtitle timing: in step" : `Subtitle timing: ${shift > 0 ? "+" : ""}${shift.toFixed(1)}s`);
    },
    [changeTiming, say],
  );

  const fixRate = useCallback(
    (scale: number) => {
      changeTiming({ shift: 0, scale }, "rate_fix");
      say("Subtitle speed fixed");
    },
    [changeTiming, say],
  );

  // Two places the viewer has put in step, early and late, give the shift and the stretch together.
  const markSync = useCallback(() => {
    const element = video.current;
    if (!element) return;
    const point = { file: fileTime(element.currentTime, timingNow.current), video: element.currentTime };
    const first = marks.current[0];
    if (!first) {
      marks.current = [point];
      setMarked(1);
      return;
    }
    const fixed = twoPoint(first, point);
    if (!fixed) {
      say("Those places do not line up: pick two lines at least a minute apart, in order");
      return;
    }
    marks.current = [];
    setMarked(0);
    changeTiming(fixed, "two_point");
    say("Subtitles lined up");
  }, [changeTiming, say]);

  const changeStyle = useCallback((change: Partial<CueStyle>) => {
    setCueStyle((was) => {
      const next = { ...was, ...change };
      writeStyle(next);
      return next;
    });
    events.subtitlesAdjusted({ kind: "look" });
  }, []);

  const toggle = useCallback(() => {
    const element = video.current;
    if (!element) return;
    // A guest asks the host, and plays or pauses when the host says so.
    if (party.role === "guest") return party.ask({ t: element.paused ? "play" : "pause" });
    if (element.paused) element.play().catch(() => {
      endTelemetry.current("failed");
      callbacks.current.onError("Playback could not be started.");
    });
    else element.pause();
  }, [party]);

  const seekTo = useCallback(
    (to: number) => {
      if (party.role === "guest") party.ask({ t: "seek", position: to });
      else if (video.current) video.current.currentTime = to;
    },
    [party],
  );

  const seekBy = useCallback(
    (delta: number) => {
      const element = video.current;
      // With no length known there is nowhere to clamp to, and a seek would only rewind.
      if (!element || !(finite(element.duration) > 0)) return;
      seekTo(Math.min(Math.max(0, element.currentTime + delta), element.duration));
      say(`${delta > 0 ? "+" : "−"}${Math.abs(delta)}s`);
    },
    [say, seekTo],
  );

  const toggleFullscreen = useCallback(async () => {
    const element = video.current as (HTMLVideoElement & { webkitEnterFullscreen?: () => void }) | null;
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else if (frame.current?.requestFullscreen) await frame.current.requestFullscreen();
      // iPhone Safari allows fullscreen only for the video itself, with its own controls.
      else element?.webkitEnterFullscreen?.();
    } catch {
      // Refused by the browser: nothing to do.
    }
  }, []);

  const togglePip = useCallback(async () => {
    try {
      if (document.pictureInPictureElement) await document.exitPictureInPicture();
      else await video.current?.requestPictureInPicture();
      events.playerFeatureUsed({ feature: "picture_in_picture" });
    } catch {
      // Refused, for instance while the video is still loading: nothing to do.
    }
  }, []);
  useEffect(() => setCanPip(document.pictureInPictureEnabled === true), []);

  // In a party the host's picture sets the pace and a guest is kept in step with it, so the
  // speed is the party's, not the viewer's.
  const speedChosen = party.role === "none";
  const changeSpeed = useCallback(
    (next: number) => {
      setSpeed(next);
      writeSpeed(next);
      say(next === 1 ? "Normal speed" : `Speed ${next}x`);
      events.playbackSpeedChanged({ speed: next });
    },
    [say],
  );
  /** The speed the picture runs at, and the one a new picture starts at. */
  const applySpeed = useCallback(() => {
    const element = video.current;
    if (!element) return;
    element.defaultPlaybackRate = speedChosen ? speed : 1;
    element.playbackRate = speedChosen ? speed : 1;
  }, [speed, speedChosen]);
  useEffect(applySpeed, [applySpeed]);

  // A click plays or pauses, a double click is fullscreen and plays nothing: so a click waits a
  // moment to see if another follows. On a touch screen a double tap on the left or right third
  // goes back or forward ten seconds instead.
  const click = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** What the last press was made with: Safari's click event does not say. */
  const pointer = useRef("mouse");
  const onPicture = useCallback(
    (event: React.MouseEvent<HTMLVideoElement>) => {
      if (click.current) {
        clearTimeout(click.current);
        click.current = null;
        const box = event.currentTarget.getBoundingClientRect();
        const across = (event.clientX - box.left) / box.width;
        const touch = pointer.current === "touch";
        if (touch && across < 1 / 3) seekBy(-10);
        else if (touch && across > 2 / 3) seekBy(10);
        else void toggleFullscreen();
        if (touch && (across < 1 / 3 || across > 2 / 3)) events.playerFeatureUsed({ feature: "double_tap_seek" });
        return;
      }
      click.current = setTimeout(() => {
        click.current = null;
        toggle();
      }, DOUBLE_CLICK);
    },
    [seekBy, toggle, toggleFullscreen],
  );
  useEffect(
    () => () => {
      if (click.current) clearTimeout(click.current);
    },
    [],
  );

  useEffect(() => {
    if (video.current) video.current.volume = volume;
    if (video.current) video.current.muted = muted;
    if (restored) writeSound({ volume, muted });
  }, [volume, muted, restored]);
  useEffect(() => {
    const change = () => setFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener("fullscreenchange", change);
    return () => document.removeEventListener("fullscreenchange", change);
  }, []);
  // A film in fullscreen is watched sideways, and the screen stays on while it plays.
  useEffect(() => (fullscreen ? lockLandscape() : undefined), [fullscreen]);
  useEffect(() => (playing ? keepScreenOn() : undefined), [playing]);

  const wake = useCallback(() => {
    setVisible(true);
    if (idle.current) clearTimeout(idle.current);
    // Controls stay while paused, so a paused frame never hides the way to resume.
    idle.current = setTimeout(() => {
      if (!video.current?.paused) setVisible(false);
    }, IDLE_FOR);
  }, []);
  useEffect(
    () => () => {
      if (idle.current) clearTimeout(idle.current);
    },
    [],
  );

  // Report the position on a timer, and once more on the way out.
  useEffect(() => {
    const report = () => {
      const element = video.current;
      if (element && finite(element.duration) > 0) callbacks.current.onProgress(element.currentTime, element.duration);
    };
    const timer = setInterval(report, REPORT_EVERY);
    return () => {
      clearInterval(timer);
      report();
    };
  }, [src]);

  // Keys act anywhere on the page while the player is up, except in a field.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName) || event.metaKey || event.ctrlKey || event.altKey) return;
      // Holding a key repeats it. Seeking and volume may go on; the rest would flip back and forth
      // or send a report for each repeat.
      if (event.repeat && !event.key.startsWith("Arrow")) {
        event.preventDefault();
        return;
      }
      const handled = (() => {
        switch (event.key) {
          case " ":
          case "k":
            toggle();
            return true;
          case "ArrowRight":
          case "l":
            seekBy(10);
            return true;
          case "ArrowLeft":
          case "j":
            seekBy(-10);
            return true;
          case "Home":
            seekTo(0);
            return true;
          case "0":
          case "1":
          case "2":
          case "3":
          case "4":
          case "5":
          case "6":
          case "7":
          case "8":
          case "9": {
            const length = finite(video.current?.duration ?? 0);
            if (length > 0) seekTo((length * Number(event.key)) / 10);
            return length > 0;
          }
          case ",":
          case ".": {
            // One frame, taken as a twenty-fourth of a second as the file's own rate is not known here.
            const element = video.current;
            if (!element?.paused) return false;
            seekTo(Math.max(0, element.currentTime + (event.key === "." ? 1 : -1) / 24));
            events.playerFeatureUsed({ feature: "frame_step" });
            return true;
          }
          case "<":
          case ">":
            if (!speedChosen) return false;
            changeSpeed(stepSpeed(speed, event.key === ">" ? 1 : -1));
            events.playerFeatureUsed({ feature: "speed_key" });
            return true;
          case "c":
            if (subtitles.length === 0) return false;
            choose(active ? null : (optionForChoice(subtitles, readChoice()) ?? subtitles[0]));
            events.playerFeatureUsed({ feature: "captions_key" });
            return true;
          case "i":
            if (!canPip) return false;
            void togglePip();
            return true;
          case "?":
            setPanel((open) => (open === "shortcuts" ? null : "shortcuts"));
            events.playerFeatureUsed({ feature: "shortcuts_panel" });
            return true;
          case "ArrowUp":
            setVolume((value) => Math.min(1, value + 0.1));
            setMuted(false);
            return true;
          case "ArrowDown":
            setVolume((value) => Math.max(0, value - 0.1));
            return true;
          case "m":
            setMuted((value) => !value);
            return true;
          case "z":
          case "x":
            if (!active) return false;
            shiftSubtitles(event.key === "x" ? 0.1 : -0.1);
            return true;
          case "f":
            void toggleFullscreen();
            return true;
          case "Escape":
            if (panel) setPanel(null);
            return panel !== null;
          default:
            return false;
        }
      })();
      if (handled) {
        event.preventDefault();
        wake();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, canPip, changeSpeed, choose, panel, seekBy, seekTo, shiftSubtitles, speed, speedChosen, subtitles, toggle, toggleFullscreen, togglePip, wake]);

  // The lock screen, the headphone keys and the picture-in-picture window act through the same
  // functions as the buttons, so a guest in a party still asks the host.
  const actions = useRef({ toggle, seekBy, seekTo, onNext });
  useEffect(() => {
    actions.current = { toggle, seekBy, seekTo, onNext };
  });
  const hasNext = Boolean(onNext);
  useEffect(() => {
    const element = video.current;
    if (!("mediaSession" in navigator) || !element) return undefined;
    const session = navigator.mediaSession;
    session.metadata = new MediaMetadata({ title });
    const handlers: [MediaSessionAction, MediaSessionActionHandler | null][] = [
      ["play", () => element.paused && actions.current.toggle()],
      ["pause", () => !element.paused && actions.current.toggle()],
      ["seekbackward", () => actions.current.seekBy(-10)],
      ["seekforward", () => actions.current.seekBy(10)],
      ["seekto", (details) => details.seekTime !== undefined && actions.current.seekTo(details.seekTime)],
      ["nexttrack", hasNext ? () => actions.current.onNext?.() : null],
    ];
    const set = (action: MediaSessionAction, handler: MediaSessionActionHandler | null) => {
      try {
        session.setActionHandler(action, handler);
      } catch {
        // This browser does not know the action: the others still work.
      }
    };
    handlers.forEach(([action, handler]) => set(action, handler));
    const place = () => {
      const length = finite(element.duration);
      if (length > 0 && element.currentTime <= length) session.setPositionState({ duration: length, position: element.currentTime, playbackRate: element.playbackRate });
    };
    element.addEventListener("timeupdate", place);
    return () => {
      element.removeEventListener("timeupdate", place);
      handlers.forEach(([action]) => set(action, null));
      session.metadata = null;
    };
  }, [title, hasNext]);

  const shown = visible || !playing || panel !== null;
  const togglePanel = (which: Panel) => {
    setPanel((open) => (open === which ? null : which));
  };

  return (
    <div
      ref={frame}
      onMouseMove={wake}
      onTouchStart={wake}
      style={{ "--cues-lift": shown ? CUES_LIFT : "0px" } as CSSProperties}
      {...cueAttributes(cueStyle)}
      className={cn("fixed inset-0 z-[60] overflow-hidden bg-black", !shown && "cursor-none")}
    >
      <video
        ref={video}
        playsInline
        crossOrigin="anonymous"
        preload={party.role === "guest" ? "auto" : "metadata"}
        className="size-full touch-manipulation"
        onPointerDown={(event) => {
          pointer.current = event.pointerType;
        }}
        onClick={onPicture}
        onLoadedMetadata={(event) => {
          const element = event.currentTarget;
          applySpeed();
          setReady(true);
          publish(false);
          if (!resumed.current) {
            // A host with company waits for the guests to be ready, so no one starts behind; a
            // guest starts when the host does. Anyone else starts on their own, as they pressed Play
            // to get here, and a browser that refuses leaves the play button for them.
            if (party.role === "host" && party.members.length > 1) hold();
            else if (party.role !== "guest") element.play().catch(() => {});
          }
          resumed.current = true;
        }}
        onCanPlay={() => report("ready")}
        onPlay={() => {
          setPlaying(true);
          wake();
          publish(false);
        }}
        onSeeked={() => publish(false)}
        onPause={() => {
          setPlaying(false);
          setVisible(true);
          publish(false);
          const element = video.current;
          if (element && finite(element.duration) > 0) callbacks.current.onProgress(element.currentTime, element.duration);
        }}
        onWaiting={() => {
          setReady(false);
          report("loading");
          publish(false);
        }}
        onPlaying={() => {
          setReady(true);
          publish(false);

        }}
        onEnded={() => callbacks.current.onNext?.()}
        onError={(event) => {
          void explainFailure(src, event.currentTarget.error?.code).then(({ message, unplayable }) =>
            callbacks.current.onError(message, unplayable),
          );
        }}
      >
        {active && (
          <track key={active.id} id={active.id} kind="subtitles" src={active.url} srcLang={active.lang} label={active.language} />
        )}
      </video>

      {!ready && !failure && (
        <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-2">
          <Spinner />
          <p className="text-sm font-semibold text-ink">{isHls ? "Converting for your browser" : "Buffering"}</p>
          <DesktopHint />
        </div>
      )}

      {failure && (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-5 px-8 text-center">
          <p className="max-w-xs text-[15px] leading-relaxed text-dim">{failure.message}</p>
          {failure.retry && <Button look="secondary" onClick={failure.retry.run}>{failure.retry.label}</Button>}
        </div>
      )}

      {note && !failure && (
        <div className="pointer-events-none absolute left-1/2 top-[calc(5rem+var(--top))] max-w-[90%] -translate-x-1/2 rounded-full bg-black/60 px-4 py-2 text-center text-sm text-ink">
          {note}
        </div>
      )}

      {hostChoosing && (
        <div className="absolute inset-0 flex items-center justify-center bg-canvas/95">
          <StateCard eyebrow="The host" title={CHOOSING[hostChoosing]} detail="Playback is paused for everyone until they are done." />
        </div>
      )}

      {held && (
        <div className="pointer-events-none absolute left-1/2 top-1/3 -translate-x-1/2 rounded-full bg-black/60 px-4 py-2 text-sm font-semibold text-ink">
          Waiting for {party.waitingFor.length > 0 ? party.waitingFor.join(", ") : "everyone"}…
        </div>
      )}

      {blocked && (
        <div className="absolute inset-0 flex items-center justify-center bg-canvas/80">
          <StateCard eyebrow="The party is playing" title="Tap to join in" detail="Your browser needs a tap before it will play the picture.">
            <Button onClick={tapToPlay}>Play</Button>
          </StateCard>
        </div>
      )}

      {party.role === "guest" && (party.reconnecting || party.hostSilent) && (
        <div className="pointer-events-none absolute left-1/2 top-[calc(5rem+var(--top))] -translate-x-1/2 rounded-full bg-black/60 px-4 py-2 text-sm font-semibold text-ink">
          {party.reconnecting ? "Getting back into the party…" : "No word from the host…"}
        </div>
      )}

      {party.role === "host" && playing && !held && party.waitingFor.length > 0 && (
        <button
          type="button"
          onClick={toggle}
          className="absolute left-1/2 top-[calc(5rem+var(--top))] -translate-x-1/2 cursor-pointer rounded-full bg-black/60 px-4 py-2 text-sm font-semibold text-ink"
        >
          {party.waitingFor.join(", ")} {party.waitingFor.length > 1 ? "are" : "is"} buffering · Pause
        </button>
      )}

      {message && (
        <div className="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-black/60 px-4 py-2 text-sm font-semibold text-ink">
          {message}
        </div>
      )}

      <div className={cn("transition-opacity duration-300", shown ? "opacity-100" : "pointer-events-none opacity-0")}>
        <div className="absolute inset-x-0 top-0 bg-gradient-to-b from-canvas/85 to-transparent pt-[var(--top)]">
          <div className="gutter flex h-14 items-center gap-4">
            <IconButton label="Back" onClick={onBack}>
              <ChevronLeft className="size-5" />
            </IconButton>
            <p className="min-w-0 flex-1 truncate text-[15px] font-semibold text-ink">{title}</p>
            <PartyButton />
          </div>
        </div>

        <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-canvas/90 via-canvas/60 to-transparent pt-16">
          <div className="gutter flex flex-col gap-1 pb-4">
            <Timeline video={video} onSeek={seekTo} />

            <div className="flex items-center sm:gap-1">
              <IconButton label={playing ? "Pause" : "Play"} onClick={toggle} className="size-10 sm:size-9">
                {playing ? <Pause className="size-5 fill-current" /> : <Play className="size-5 fill-current" />}
              </IconButton>
              <IconButton label="Back 10 seconds" onClick={() => seekBy(-10)} className="size-10 sm:size-9">
                <RotateCcw className="size-[18px]" />
              </IconButton>
              <IconButton label="Forward 10 seconds" onClick={() => seekBy(10)} className="size-10 sm:size-9">
                <RotateCw className="size-[18px]" />
              </IconButton>
              <div className="group/volume hidden items-center sm:flex">
                <IconButton
                  label={muted || volume === 0 ? "Unmute" : "Mute"}
                  onClick={() => {
                    // At volume 0 there is nothing to unmute: bring the sound back to half.
                    if (volume === 0) setVolume(0.5);
                    setMuted(volume === 0 ? false : !muted);
                  }}
                >
                  {muted || volume === 0 ? <VolumeX className="size-[18px]" /> : <Volume2 className="size-[18px]" />}
                </IconButton>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={muted ? 0 : volume}
                  aria-label="Volume"
                  onChange={(event) => {
                    setVolume(Number(event.target.value));
                    setMuted(false);
                  }}
                  className="hidden h-1 w-0 cursor-pointer opacity-0 accent-accent transition-all group-hover/volume:ml-1 group-hover/volume:w-20 group-hover/volume:opacity-100 sm:block"
                />
              </div>

              <div className="flex-1" />

              {speedChosen && (
                <button
                  type="button"
                  onClick={() => togglePanel("speed")}
                  aria-label="Playback speed"
                  className="flex h-10 min-w-10 cursor-pointer items-center justify-center rounded-full px-2 text-xs font-semibold tabular-nums text-ink transition-colors hover:bg-wash-2 sm:h-9"
                >
                  {speed}x
                </button>
              )}
              <IconButton
                label="Captions"
                title={subtitles.length > 0 ? "Subtitles" : subtitlesLoading ? "Looking for subtitles" : "No subtitles found"}
                disabled={subtitles.length === 0}
                onClick={() => togglePanel("subtitles")}
                className="size-10 sm:size-9"
              >
                <Captions className="size-[18px]" />
              </IconButton>
              {sources && (
                <IconButton label="Versions" title="Versions" onClick={() => togglePanel("sources")} className="size-10 sm:size-9">
                  <Layers className="size-[18px]" />
                </IconButton>
              )}
              {episodes && (
                <button
                  type="button"
                  onClick={() => togglePanel("episodes")}
                  aria-label="Episodes"
                  className="flex h-10 w-10 cursor-pointer items-center justify-center gap-1.5 rounded-full text-xs font-semibold text-ink transition-colors hover:bg-wash-2 sm:h-9 sm:w-auto sm:px-2.5"
                >
                  <List className="size-[18px]" />
                  <span className="hidden sm:inline">Episodes</span>
                </button>
              )}
              {onNext && (
                <IconButton label="Next episode" onClick={onNext} className="size-10 sm:size-9 max-[359px]:hidden">
                  <SkipForward className="size-[18px]" />
                </IconButton>
              )}
              {canPip && (
                <IconButton label="Picture in picture" onClick={togglePip} className="size-10 max-[359px]:hidden sm:size-9">
                  <PictureInPicture2 className="size-[18px]" />
                </IconButton>
              )}
              <IconButton label="Keyboard shortcuts" onClick={() => togglePanel("shortcuts")} className="hidden sm:flex sm:size-9">
                <Keyboard className="size-[18px]" />
              </IconButton>
              <IconButton label="Fullscreen" onClick={toggleFullscreen} className="size-10 sm:size-9">
                {fullscreen ? <Minimize className="size-[18px]" /> : <Maximize className="size-[18px]" />}
              </IconButton>
            </div>
          </div>
        </div>
      </div>

      {onNext && panel === null && <NextOffer video={video} onNext={onNext} />}

      {episodes && panel === "episodes" && (
        <SidePanel title="Episodes" onClose={() => setPanel(null)}>
          {episodes}
        </SidePanel>
      )}
      {panel === "subtitles" && subtitles.length > 0 && (
        <SidePanel title="Subtitles" onClose={() => setPanel(null)}>
          <CaptionsMenu subtitles={subtitles} active={active} onChoose={choose} />
          {active && (
            <SubtitleTools
              timing={timing}
              marked={marked}
              style={cueStyle}
              onNudge={shiftSubtitles}
              onRateFix={fixRate}
              onMark={markSync}
              onReset={() => changeTiming(IN_STEP, "reset")}
              onStyle={changeStyle}
            />
          )}
        </SidePanel>
      )}
      {speedChosen && panel === "speed" && (
        <SidePanel title="Speed" onClose={() => setPanel(null)}>
          <SpeedMenu speed={speed} onChoose={changeSpeed} />
        </SidePanel>
      )}
      {panel === "shortcuts" && (
        <SidePanel title="Keyboard shortcuts" onClose={() => setPanel(null)}>
          <Shortcuts />
        </SidePanel>
      )}
      {sources && panel === "sources" && (
        <SidePanel title="Versions" onClose={() => setPanel(null)}>
          {sources({
            position: () => video.current?.currentTime ?? 0,
            close: () => setPanel(null),
          })}
        </SidePanel>
      )}
    </div>
  );
}
