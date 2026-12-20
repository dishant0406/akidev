"use client";

import { SkipForward } from "lucide-react";
import { useEffect, useState, type RefObject } from "react";

import { finite, formatSeconds } from "@/lib/utils";

import { Button } from "./button";

/** "Next episode" is offered this many seconds before the end. */
const NEXT_OFFER = 40;

/**
 * Where the picture is, kept here and not in the player: the position changes four times a second,
 * and only the seek bar and the next-episode card need to be drawn again when it does.
 */
function useVideoTime(video: RefObject<HTMLVideoElement>) {
  const [time, setTime] = useState({ position: 0, duration: 0, buffered: 0 });
  useEffect(() => {
    const element = video.current;
    if (!element) return undefined;
    const read = () => {
      const last = element.buffered.length - 1;
      setTime({ position: element.currentTime, duration: finite(element.duration), buffered: last >= 0 ? element.buffered.end(last) : 0 });
    };
    const names = ["timeupdate", "durationchange", "loadedmetadata", "progress", "seeked"];
    names.forEach((name) => element.addEventListener(name, read));
    read();
    return () => names.forEach((name) => element.removeEventListener(name, read));
  }, [video]);
  return time;
}

/** The time played, the seek bar and the time left. */
export function Timeline({ video, onSeek }: { video: RefObject<HTMLVideoElement>; onSeek: (seconds: number) => void }) {
  const { position, duration, buffered } = useVideoTime(video);
  const remaining = Math.max(duration - position, 0);
  return (
    <div className="flex items-center gap-3 text-xs tabular-nums text-ink">
      <span className="w-11 text-right sm:w-12">{formatSeconds(position)}</span>
      <Seek position={position} duration={duration} buffered={buffered} onSeek={onSeek} />
      <span className="w-11 sm:w-12">{duration > 0 ? `−${formatSeconds(remaining)}` : "--:--"}</span>
    </div>
  );
}

/** The card that offers the next episode in the last seconds of this one. */
export function NextOffer({ video, onNext }: { video: RefObject<HTMLVideoElement>; onNext: () => void }) {
  const { position, duration } = useVideoTime(video);
  if (duration === 0 || duration - position > NEXT_OFFER) return null;
  return (
    <div className="gutter absolute bottom-[150px] right-0 flex justify-end">
      <div className="flex max-w-full items-center gap-3 material-panel rounded-xl px-4 py-3 shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]">
        <span className="text-sm font-semibold text-ink">Next episode</span>
        <Button look="secondary" icon={<SkipForward className="size-4" />} onClick={onNext}>
          Play now
        </Button>
      </div>
    </div>
  );
}

/** The seek bar: buffered behind played, with a handle that grows under the pointer and the time there. */
function Seek({ position, duration, buffered, onSeek }: { position: number; duration: number; buffered: number; onSeek: (seconds: number) => void }) {
  const seekable = duration > 0;
  // While the bar is held it follows the hand and the seek is made once, when it is let go: a
  // party would otherwise be told about every step of the drag.
  const [scrub, setScrub] = useState<number | null>(null);
  /** Where the pointer is over the bar, 0 to 1, for the time shown above it. */
  const [hover, setHover] = useState<number | null>(null);
  const shownAt = scrub ?? position;
  const commit = () => {
    if (scrub === null) return;
    onSeek(scrub);
    setScrub(null);
  };
  const played = seekable ? Math.min((shownAt / duration) * 100, 100) : 0;
  const loaded = seekable ? Math.min((buffered / duration) * 100, 100) : 0;
  return (
    <div
      className="group/seek relative flex h-8 flex-1 items-center sm:h-5"
      onPointerMove={(event) => {
        const box = event.currentTarget.getBoundingClientRect();
        setHover(Math.min(1, Math.max(0, (event.clientX - box.left) / box.width)));
      }}
      onPointerLeave={() => setHover(null)}
    >
      {seekable && hover !== null && (
        <span
          className="pointer-events-none absolute -top-7 -translate-x-1/2 rounded-md bg-black/70 px-1.5 py-0.5 text-[11px] font-semibold text-ink"
          style={{ left: `${hover * 100}%` }}
        >
          {formatSeconds(hover * duration)}
        </span>
      )}
      <div className="relative h-0.5 w-full rounded-full bg-wash-2 transition-all group-hover/seek:h-1">
        <div className="absolute inset-y-0 left-0 rounded-full bg-ink/30" style={{ width: `${loaded}%` }} />
        <div className="absolute inset-y-0 left-0 rounded-full bg-accent" style={{ width: `${played}%` }} />
        <div
          className="absolute top-1/2 size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-ink opacity-0 transition-opacity group-hover/seek:opacity-100 [@media(hover:none)]:opacity-100"
          style={{ left: `${played}%` }}
        />
      </div>
      <input
        type="range"
        min={0}
        max={seekable ? duration : 0}
        step={1}
        value={seekable ? shownAt : 0}
        aria-label="Seek"
        aria-valuetext={seekable ? `${formatSeconds(shownAt)} of ${formatSeconds(duration)}` : undefined}
        disabled={!seekable}
        onChange={(event) => setScrub(Number(event.target.value))}
        onPointerUp={commit}
        onPointerCancel={commit}
        onKeyUp={commit}
        onBlur={commit}
        className="absolute inset-0 size-full cursor-pointer opacity-0"
      />
    </div>
  );
}
