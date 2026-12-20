"use client";

import { SPEEDS } from "@/lib/player-settings";

import { Row } from "./captions-menu";

/** The speeds to pick from; the one in use is ticked. */
export function SpeedMenu({ speed, onChoose }: { speed: number; onChoose: (speed: number) => void }) {
  return (
    <div role="menu" className="flex flex-col gap-1 px-2 py-1 pb-3">
      {SPEEDS.map((each) => (
        <Row key={each} selected={each === speed} onClick={() => onChoose(each)}>
          <span className="text-sm font-semibold text-ink">{each === 1 ? "Normal" : `${each}x`}</span>
        </Row>
      ))}
    </div>
  );
}

/** What each key does, as the player's key handler does it. */
const SHORTCUTS = [
  ["Space or K", "Play or pause"],
  ["← or J", "Back 10 seconds"],
  ["→ or L", "Forward 10 seconds"],
  ["0 to 9", "Jump to 0% to 90%"],
  ["Home", "Back to the start"],
  [", and .", "One frame back or forward, while paused"],
  ["< and >", "Slower and faster"],
  ["↑ and ↓", "Volume"],
  ["M", "Mute"],
  ["C", "Subtitles on or off"],
  ["Z and X", "Subtitles earlier or later"],
  ["I", "Picture in picture"],
  ["F", "Fullscreen"],
  ["?", "This list"],
];

export function Shortcuts() {
  return (
    <dl className="flex flex-col gap-1 px-5 pb-4 pt-2 text-sm">
      {SHORTCUTS.map(([keys, does]) => (
        <div key={keys} className="flex items-baseline justify-between gap-4 py-1.5">
          <dt className="font-semibold text-ink">{keys}</dt>
          <dd className="text-right text-dim">{does}</dd>
        </div>
      ))}
    </dl>
  );
}
