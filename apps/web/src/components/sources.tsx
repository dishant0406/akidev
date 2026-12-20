"use client";

import { useEffect, useState } from "react";

import { events } from "@/lib/analytics-events";
import { parseMediaId } from "@/lib/media-id";
import {
  groupReleases,
  languageName,
  languagesFound,
  orderReleases,
  playingRelease,
  releaseFacts,
  releaseHeadline,
  releaseSources,
  releaseTags,
  splitByLanguage,
  type Order,
} from "@/lib/releases";
import { cn } from "@/lib/utils";
import { useReleases } from "@/query/use-releases";
import type { Release } from "@/types/media";

import { Button } from "./button";
import { Skeleton, StateCard } from "./states";

type From = "player" | "waiting" | "error_card";

/**
 * The body of the versions panel: every version found for an episode or film, to play one of them
 * instead of the one chosen for you, and the language to watch in. Mounted only while the panel is
 * open, so the search (about ten seconds the first time) is not paid for by a viewer who never looks.
 *
 * `picked` is the release the viewer chose, `playedTitle` the one the server reported playing;
 * either marks a row. `language` is the code the viewer watches in, or null for any.
 */
export default function Sources({
  id,
  picked,
  playedTitle,
  language,
  from,
  onLanguage,
  onPick,
}: {
  id: string | undefined;
  picked: string | null;
  playedTitle: string | null;
  language: string | null;
  from: From;
  onLanguage: (code: string | null) => void;
  onPick: (release: Release, index: number) => void;
}) {
  const query = useReleases(id, true);
  const [order, setOrder] = useState<Order>("best");
  // Said once when the panel opens, not again if the screen behind it changes.
  const [openedFrom] = useState(from);
  useEffect(() => {
    events.versionsOpened({ from: openedFrom });
  }, [openedFrom]);

  if (query.isLoading) {
    return (
      <div className="flex flex-col gap-1 p-2" aria-busy>
        {Array.from({ length: 6 }, (_, index) => (
          <div key={index} className="flex flex-col gap-2 rounded-lg px-3 py-3">
            <Skeleton className="h-4 w-11/12 bg-wash" />
            <Skeleton className="h-3 w-2/3 bg-wash" />
          </div>
        ))}
      </div>
    );
  }

  if (query.isError) {
    return (
      <Note title="Couldn't list the versions" detail={query.error instanceof Error ? query.error.message : "The API did not respond."}>
        <Button look="secondary" onClick={() => void query.refetch()}>
          Try again
        </Button>
      </Note>
    );
  }

  const releases = query.data ?? [];
  if (releases.length === 0) {
    return <Note title="No versions yet" detail="Nothing is listed for this one. Check back later; new versions appear as they are shared." />;
  }

  const film = parseMediaId(id)?.contentType === "movie";
  const { common, other } = groupReleases(releases);
  const playing = playingRelease(releases, picked, playedTitle);
  const row = (release: Release, index: number) => (
    <Row key={release.id} release={release} film={film} playing={release.id === playing} onPick={() => onPick(release, index)} />
  );
  const found = languagesFound(common);
  const ordered = orderReleases(common, order);
  const languageLabel = language ? languageName(language) : "";
  const { named, rest } = language ? splitByLanguage(ordered, language) : { named: [], rest: ordered };

  return (
    <div className="flex flex-col gap-1 p-2">
      <div className="flex flex-col gap-3 px-3 pb-3 pt-1">
        {(found.length > 0 || language) && (
          <Choices label="Language">
            <Chip selected={language === null} onClick={() => onLanguage(null)}>
              Any
            </Chip>
            {found.map(({ code, count }) => (
              <Chip key={code} selected={language === code} onClick={() => onLanguage(code)}>
                {languageName(code)} ({count})
              </Chip>
            ))}
            {language && !found.some(({ code }) => code === language) && (
              <Chip selected onClick={() => onLanguage(language)}>
                {languageName(language)} (0)
              </Chip>
            )}
          </Choices>
        )}
        <Choices label="Order">
          <Chip selected={order === "best"} onClick={() => setOrder("best")}>
            Best first
          </Chip>
          <Chip selected={order === "smallest"} onClick={() => setOrder("smallest")}>
            Smallest first
          </Chip>
        </Choices>
      </div>
      {language && named.length === 0 && (
        <p className="px-3 pb-2 text-sm text-dim">No version says {languageLabel}. These are the ones found.</p>
      )}
      {named.length > 0 && (
        <>
          <p className="caps px-3 pb-1 text-faint">{languageLabel}</p>
          {named.map((release, index) => row(release, index))}
          {rest.length > 0 && <p className="caps px-3 pb-1 pt-5 text-faint">Other versions</p>}
        </>
      )}
      {rest.map((release, index) => row(release, named.length + index))}
      {other.length > 0 && (
        <>
          <p className="caps px-3 pb-2 pt-6 text-faint">Other formats · may not play in every browser</p>
          {orderReleases(other, order).map((release, index) => row(release, ordered.length + index))}
        </>
      )}
    </div>
  );
}

function Choices({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap items-center gap-1.5">
      <span className="caps mr-1 text-faint">{label}</span>
      {children}
    </div>
  );
}

function Chip({ selected, onClick, children }: { selected: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      aria-pressed={selected}
      onClick={onClick}
      className={cn(
        "cursor-pointer whitespace-nowrap rounded-md px-2.5 py-1 text-xs font-medium transition-colors duration-150",
        selected ? "bg-wash-2 text-ink" : "text-dim hover:bg-wash hover:text-ink",
      )}
    >
      {children}
    </button>
  );
}

/** A release is named "The.Movie.1994.1080p.BluRay.x264-GROUP": dots stand in for spaces, so show spaces. */
function readable(name: string): string {
  return !name.includes(" ") && (name.match(/\./g)?.length ?? 0) >= 3 ? name.replace(/\./g, " ") : name;
}

function Row({ release, film, playing, onPick }: { release: Release; film: boolean; playing: boolean; onPick: () => void }) {
  const [open, setOpen] = useState(false);
  const tags = releaseTags(release, film);
  return (
    <div className={cn("relative rounded-md transition-colors duration-150 hover:bg-wash", playing && "bg-wash")}>
      {playing && <span aria-hidden className="absolute inset-y-3 left-0 w-0.5 rounded-full bg-accent" />}
      <button
        type="button"
        onClick={onPick}
        aria-current={playing ? "true" : undefined}
        className="flex w-full cursor-pointer flex-col gap-1.5 px-3 pb-1.5 pt-3 text-left"
      >
        <span className="break-words text-[13px] font-medium leading-snug text-ink">{releaseHeadline(release) || readable(release.title)}</span>
        {(playing || tags.length > 0) && (
          <span className="flex flex-wrap items-center gap-x-2.5 text-xs text-dim">
            {playing && <span className="caps whitespace-nowrap text-accent">Playing</span>}
            {tags.map((tag) => (
              <span key={tag} className={cn("whitespace-nowrap", tag === "Starts fast" && "text-accent")}>
                {tag}
              </span>
            ))}
          </span>
        )}
      </button>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="cursor-pointer px-3 pb-2.5 text-xs text-faint transition-colors hover:text-dim"
      >
        {open ? "Hide details" : "Details"}
      </button>
      {open && (
        <div className="flex flex-col gap-1 break-words px-3 pb-3 text-xs text-dim">
          <p>{readable(release.title)}</p>
          <p>{releaseFacts(release).join(" · ")}</p>
          {releaseSources(release).length > 0 && <p>{releaseSources(release).join(" · ")}</p>}
        </div>
      )}
    </div>
  );
}

function Note({ title, detail, children }: { title: string; detail: string; children?: React.ReactNode }) {
  return (
    <StateCard title={title} detail={detail} compact>
      {children}
    </StateCard>
  );
}
