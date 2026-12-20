"use client";

import { Minus, Plus } from "lucide-react";
import type { ReactNode } from "react";

import { BACKGROUNDS, COLORS, RAISES, RATE_FIXES, SIZES, type CueStyle, type Timing } from "@/lib/subtitles";
import { cn } from "@/lib/utils";

import { Button, IconButton } from "./button";

/**
 * Under the subtitle list: moving the words in time (a step, a frame-rate fix, or two marked
 * points for a file that drifts) and changing how they look. All of it is the viewer's own, on
 * their own device.
 */
export function SubtitleTools({
  timing,
  marked,
  style,
  onNudge,
  onRateFix,
  onMark,
  onReset,
  onStyle,
}: {
  timing: Timing;
  /** How many of the two sync points are marked. */
  marked: number;
  style: CueStyle;
  onNudge: (seconds: number) => void;
  onRateFix: (scale: number) => void;
  onMark: () => void;
  onReset: () => void;
  onStyle: (change: Partial<CueStyle>) => void;
}) {
  const changed = timing.shift !== 0 || timing.scale !== 1;
  return (
    <div className="flex flex-col gap-5 border-t border-ink/10 px-5 pb-6 pt-4">
      <Group title="Timing">
        <div className="flex items-center gap-2">
          <IconButton label="Subtitles earlier" onClick={() => onNudge(-0.5)}>
            <Minus className="size-4" />
          </IconButton>
          <span className="w-24 text-center text-sm font-semibold tabular-nums text-ink">
            {timing.shift > 0 ? "+" : ""}
            {timing.shift.toFixed(1)} s
          </span>
          <IconButton label="Subtitles later" onClick={() => onNudge(0.5)}>
            <Plus className="size-4" />
          </IconButton>
          <div className="flex-1" />
          {changed && (
            <Button look="ghost" onClick={onReset}>
              Reset
            </Button>
          )}
        </div>
        <p className="text-xs text-dim">
          Half a second a press. The keys Z and X move it a tenth.
          {timing.scale !== 1 && ` Stretched by ${timing.scale.toFixed(4)}.`}
        </p>
      </Group>

      <Group title="Drifts as the film goes on?">
        <p className="text-xs text-dim">
          Late again after a few minutes? The file was made for another frame rate. Pick the pair that fits.
        </p>
        <div className="flex flex-wrap gap-2">
          {RATE_FIXES.map((fix) => (
            <Button key={fix.label} look="secondary" className="px-3 py-1.5 text-[13px]" onClick={() => onRateFix(fix.scale)}>
              {fix.label}
            </Button>
          ))}
        </div>
        <p className="pt-1 text-xs text-dim">
          Or mark two places. Near the start, move the subtitles until they match, then press Mark. Near the end, do the same.
        </p>
        <Button look="secondary" className="self-start px-3 py-1.5 text-[13px]" onClick={onMark}>
          {marked === 0 ? "Mark the first place" : "Mark the second place"}
        </Button>
        {marked > 0 && <p className="text-xs text-dim">First place marked. Now go to a later scene, at least a minute on.</p>}
      </Group>

      <Group title="Look">
        <Choice label="Size" values={SIZES} value={style.size} onPick={(size) => onStyle({ size })} />
        <Choice label="Colour" values={COLORS} value={style.color} onPick={(color) => onStyle({ color })} />
        <Choice label="Box" values={BACKGROUNDS} value={style.background} onPick={(background) => onStyle({ background })} />
        <Choice label="Height" values={RAISES} names={["Low", "Higher", "High"]} value={style.raise} onPick={(raise) => onStyle({ raise })} />
      </Group>
    </div>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="text-[11px] font-semibold uppercase text-faint">{title}</h3>
      {children}
    </section>
  );
}

/** One setting, as a row of buttons with the chosen one lifted. */
function Choice<T extends string | number>({
  label,
  values,
  names,
  value,
  onPick,
}: {
  label: string;
  values: readonly T[];
  names?: string[];
  value: T;
  onPick: (value: T) => void;
}) {
  return (
    <div className="flex items-center gap-3">
      <span className="w-14 shrink-0 text-sm text-dim">{label}</span>
      <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-1">
        {values.map((each, index) => (
          <button
            key={each}
            type="button"
            role="radio"
            aria-checked={each === value}
            onClick={() => onPick(each)}
            className={cn(
              "cursor-pointer rounded-md px-2.5 py-1 text-[13px] font-medium capitalize transition-colors hover:bg-wash-2",
              each === value ? "bg-wash-2 text-ink" : "text-dim",
            )}
          >
            {names?.[index] ?? each}
          </button>
        ))}
      </div>
    </div>
  );
}
