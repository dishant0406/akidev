"use client";

import { useParams, useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { Button } from "@/components/button";
import Episodes from "@/components/episodes";
import Player from "@/components/player";
import { SidePanel } from "@/components/side-panel";
import Sources from "@/components/sources";
import { Spinner, StateCard } from "@/components/states";
import { events } from "@/lib/analytics-events";
import { ApiError } from "@/lib/api";
import { ROUTES, titlePath, watchPath } from "@/constants/routes";
import { episodeCount, neighbour, titleLine } from "@/lib/episodes";
import { parseMediaId } from "@/lib/media-id";
import { playErrorMessage } from "@/lib/play";
import { record, resumeAt } from "@/lib/progress";
import { cameFrom, willReplace } from "@/lib/trail";
import { useParty } from "@/providers/party";
import { useDetail } from "@/query/use-media";
import { usePlay } from "@/query/use-play";
import { useSubtitles } from "@/query/use-subtitles";
import type { Release } from "@/types/media";

/** A release the viewer picked for one episode, and where they were in it. */
type Pick = { episode: string; release: Release; start: number | null };

/** Before this many seconds into an episode there is nothing to resume. */
const RESUME_AFTER = 5;
/** How many releases are given up on for one episode, and a host moves its party on only this soon after a source arrives. */
const SOURCE_TRIES = 3;
const SWITCH_WITHIN = 60_000;
/** How often a host that is still finding its source says so, so its guests know it is there. */
const FINDING_BEAT = 2000;

export default function WatchPage() {
  const params = useParams();
  const router = useRouter();
  const key = typeof params.key === "string" ? params.key : undefined;
  const id = typeof params.id === "string" ? params.id : undefined;

  // The title and the stream are fetched independently on purpose: the title is usually
  // already cached, finding a stream searches torrent indexers and can take far longer.
  const detail = useDetail(key);
  // Read once per episode: the position it was left at.
  const startAt = useMemo(() => (id ? resumeAt(id) : null), [id]);
  // A picked release belongs to the episode it was picked for; moving to another one forgets it.
  const [picked, setPicked] = useState<Pick | null>(null);
  const pick = picked && picked.episode === id ? picked : null;
  const resumeFrom = pick ? pick.start : startAt;
  const party = useParty();
  const guest = party.role === "guest";
  // A guest plays the very release the host plays, so everyone sees the same cut; if it cannot be
  // had, the guest says so rather than play another one out of step. The release stays when the
  // party ends, so the picture carries on instead of starting over on another source.
  const partyRelease = guest && party.item?.kind === "video" && party.item.id === id ? (party.item.release ?? null) : null;
  const kept = useRef<{ id: string; release: string } | null>(null);
  if (partyRelease && id) kept.current = { id, release: partyRelease };
  const heldRelease = !pick && kept.current && kept.current.id === id ? kept.current.release : undefined;
  // Releases that would not play for this episode, so the next best is found instead.
  const [skippedFor, setSkippedFor] = useState<{ episode: string; releases: string[] }>({ episode: "", releases: [] });
  const skipped = useMemo(() => (skippedFor.episode === id ? skippedFor.releases : []), [skippedFor, id]);
  const giveUp = useCallback(
    (release: string) => id && setSkippedFor((was) => ({ episode: id, releases: [...(was.episode === id ? was.releases : []), release] })),
    [id],
  );
  const stream = usePlay(id, resumeFrom, partyRelease ?? pick?.release.id ?? heldRelease, skipped);
  const subtitles = useSubtitles(id);
  /** The episode whose source picker is open over the "no source" screen. */
  const [choosing, setChoosing] = useState<string | null>(null);
  const [playbackError, setPlaybackError] = useState<{
    id: string;
    message: string;
  } | null>(null);

  const data = detail.data;
  const card = data?.media;
  const next = neighbour(data, id, 1);
  const previous = neighbour(data, id, -1);

  // Back to the title it was opened from steps back in the history. Pushing the title again would
  // leave the player one Back away, and the two pages would take turns for ever.
  const leave = useCallback(() => {
    const title = key ? titlePath(key) : ROUTES.HOME;
    if (cameFrom() === title) router.back();
    else {
      willReplace();
      router.replace(title);
    }
  }, [key, router]);
  // Swapping episodes replaces the page, so Back still leaves the show.
  const go = useCallback((episode: string) => key && router.replace(watchPath(key, episode)), [key, router]);

  const onProgress = useCallback(
    (position: number, duration: number) => {
      if (!card || !id) return;
      // Within seconds of the end the next episode is what to carry on with.
      record({ media: card, episodeId: id, position, duration });
    },
    [card, id],
  );

  const onNext = useCallback(() => {
    if (card && id && next) record({ media: card, episodeId: next, position: 0, duration: 0 });
    if (next) {
      const kind = parseMediaId(key)?.contentType;
      if (kind) events.episodePicked({ from: "next", kind });
      go(next);
    }
  }, [card, go, id, key, next]);

  const link = stream.data;
  const error = playbackError && playbackError.id === id ? playbackError.message : null;

  // A guest says how it is doing with this one (the picture says when it is ready), and the host's
  // list shows it: a film from a torrent can take a while to find.
  const stuck = stream.isError || (!stream.isLoading && !stream.isIdle && !link?.available) || error !== null;
  const searching = stream.isLoading || stream.isIdle;
  // The screens that say a title cannot be played (what failed, not the message).
  const errorKind = stream.isError ? (stream.error instanceof ApiError && stream.error.status === 503 ? "busy" : "play_failed") : !searching && !link?.available ? "no_source" : null;
  useEffect(() => {
    if (errorKind) events.errorShown({ place: "watch", kind: errorKind });
  }, [errorKind, id]);
  const { setStatus } = party;
  useEffect(() => {
    if (!id) return;
    // Named by the release the host plays, so what is said of one release is not taken for another.
    const key = partyRelease ? `${id}#${partyRelease}` : id;
    if (stuck) setStatus("trouble", key);
    else if (searching) setStatus("loading", key);
  }, [id, partyRelease, stuck, searching, setStatus]);

  // A host says what it is finding at once, and keeps saying so, so the guests start finding it too
  // instead of waiting for the host's picture. (The player takes over once it has loaded.)
  const { role: partyRole, publish: publishParty, members } = party;
  const pickedRelease = pick?.release.id ?? null;
  useEffect(() => {
    if (partyRole !== "host" || !id || link?.available) return undefined;
    const tell = (heartbeat: boolean) =>
      publishParty({ item: { kind: "video", id, release: pickedRelease }, playing: false, position: resumeFrom ?? 0, choosing: searching ? "finding" : undefined }, heartbeat);
    tell(false);
    const timer = setInterval(() => tell(true), FINDING_BEAT);
    return () => clearInterval(timer);
  }, [partyRole, id, link?.available, searching, pickedRelease, resumeFrom, publishParty]);

  // A host moves its party to the next source when a guest cannot get this one, soon after it
  // arrives, a few times. Guests never choose another source alone, so everyone stays on one cut.
  const releaseId = link?.available ? (link.release_id ?? null) : null;
  const linkedAt = useRef(0);
  useEffect(() => {
    linkedAt.current = Date.now();
  }, [releaseId]);
  const guestInTrouble = members.some((member) => !member.host && member.state === "trouble");
  useEffect(() => {
    if (partyRole !== "host" || pick || !guestInTrouble || !releaseId) return;
    if (skipped.length >= SOURCE_TRIES || Date.now() - linkedAt.current > SWITCH_WITHIN) return;
    giveUp(releaseId);
  }, [partyRole, pick, guestInTrouble, releaseId, skipped.length, giveUp]);

  // Picking a release plays that one, from where the viewer was.
  const choose = useCallback(
    (release: Release, position: number) => {
      if (!id) return;
      setChoosing(null);
      setPicked({
        episode: id,
        release,
        start: position >= RESUME_AFTER ? Math.floor(position) : null,
      });
    },
    [id],
  );

  const status = (children: React.ReactNode) => (
    <div className="fixed inset-0 z-[60] flex flex-col items-center justify-center bg-canvas px-6 text-center">
      <button
        type="button"
        onClick={leave}
        className="absolute left-5 top-4 cursor-pointer text-sm font-medium text-dim transition-colors hover:text-ink md:left-10"
      >
        ← Back
      </button>
      {children}
      {choosing === id && (
        <SidePanel title="Sources" onClose={() => setChoosing(null)} className="sm:bottom-4 sm:top-14">
          <Sources id={id} picked={null} playedTitle={null} onPick={(release) => choose(release, 0)} />
        </SidePanel>
      )}
    </div>
  );

  if (stream.isLoading || stream.isIdle) {
    return status(
      <StateCard title={pick ? "Finding this source" : "Finding the best source"} detail="This can take up to a minute.">
        <Spinner />
      </StateCard>,
    );
  }

  // Retrying the same source rarely helps, so a different one leads; the episodes either side are
  // plain text links.
  const ways = (retry: () => void) =>
    guest ? (
      // A guest plays what the host plays: another source would be out of step.
      <>
        <Button onClick={retry}>Try again</Button>
        <Button look="secondary" onClick={() => party.leave()}>
          Leave the party
        </Button>
      </>
    ) : (
      <>
        <Button onClick={() => setChoosing(id ?? null)}>Choose another source</Button>
        <Button look="secondary" onClick={retry}>
          Try again
        </Button>
        {previous && (
          <Button look="ghost" onClick={() => go(previous)}>
            Previous episode
          </Button>
        )}
        {next && (
          <Button look="ghost" onClick={() => go(next)}>
            Next episode
          </Button>
        )}
      </>
    );

  if (stream.isError) {
    return status(
      <StateCard eyebrow="Can't play this" tone="trouble" title="This one didn't load" detail={playErrorMessage(stream.error)}>
        {ways(() => stream.refetch())}
      </StateCard>,
    );
  }

  if (!link?.available) {
    return status(
      <StateCard
        eyebrow="No signal"
        tone="trouble"
        title="Nothing playable yet"
        detail={link?.reason || "No source answered for this title. Another source may work."}
      >
        {ways(() => stream.refetch())}
      </StateCard>,
    );
  }

  const isFilm = parseMediaId(key)?.contentType === "movie";
  const count = episodeCount(data);

  return (
    <>
      <Player
        key={id}
        mediaId={id ?? ""}
        src={link.url}
        streamType={link.stream_type}
        subtitles={subtitles.subtitles}
        release={link.release}
        releaseId={releaseId ?? pick?.release.id ?? null}
        subtitlesLoading={subtitles.loading}
        title={titleLine(data, id)}
        startAt={resumeFrom}
        onBack={leave}
        onError={(message, unplayable) => {
          // A file this browser cannot decode gives way to the next best release, unless the viewer
          // picked it or this is a guest, who plays what the host plays.
          if (unplayable && !guest && !pick && releaseId && skipped.length < SOURCE_TRIES && Date.now() - linkedAt.current <= SWITCH_WITHIN) {
            giveUp(releaseId);
            return;
          }
          if (id) setPlaybackError({ id, message });
        }}
        onProgress={onProgress}
        onNext={next && !guest ? onNext : undefined}
        sources={
          guest
            ? undefined
            : ({ position, close }) => (
                <Sources
                  id={id}
                  picked={pick?.release.id ?? null}
                  playedTitle={link.release}
                  onPick={(release) => {
                    close();
                    // The one already playing is not started over.
                    if (release.id !== pick?.release.id && (pick || release.title !== link.release)) choose(release, position());
                  }}
                />
              )
        }
        episodes={!isFilm && !guest && key && data ? <Episodes titleKey={key} count={count} list={data.episodes} currentId={id} compact /> : undefined}
      />
      {guest && party.item?.kind === "video" && party.item.id !== id && (
        <div className="fixed left-1/2 top-16 z-[70] flex -translate-x-1/2 items-center gap-3 material-panel rounded-xl px-4 py-2.5 shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]">
          <span className="text-sm text-ink">The party is watching something else.</span>
          <Button look="secondary" onClick={() => router.replace(watchPath(parseMediaId(party.item?.id)?.key ?? "", party.item?.id ?? ""))}>
            Join them
          </Button>
        </div>
      )}
      {error && (
        <p className="fixed inset-x-0 bottom-28 z-[70] mx-auto w-fit max-w-[90vw] material-panel rounded-xl px-4 py-2 text-sm text-dim shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]">
          {error}
        </p>
      )}
    </>
  );
}
