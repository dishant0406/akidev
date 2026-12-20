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
import { SLOW_START_MESSAGE, playErrorMessage } from "@/lib/play";
import { readLanguage, writeLanguage } from "@/lib/player-settings";
import { record, resumeAt } from "@/lib/progress";
import { languageName } from "@/lib/releases";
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
/** How many times a search that found releases and could play none is asked again by itself, and how long after the first ask it stops. */
const AUTO_RETRIES = 2;
const RETRY_BUDGET = 150_000;
/** How long the note about a language that was not found stays up. */
const NOTE_FOR = 8000;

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
  // Where to carry on from after the language changed, which starts the best version in it over.
  const [restart, setRestart] = useState<{ episode: string; start: number | null } | null>(null);
  const restartHere = restart && restart.episode === id ? restart : null;
  const resumeFrom = pick ? pick.start : restartHere ? restartHere.start : startAt;
  // The language the viewer watches in, read once the page is up so the first draw matches the server's.
  const [language, setLanguage] = useState<string | null>(null);
  const [languageRead, setLanguageRead] = useState(false);
  useEffect(() => {
    setLanguage(readLanguage());
    setLanguageRead(true);
  }, []);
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
  const stream = usePlay(id, resumeFrom, partyRelease ?? pick?.release.id ?? heldRelease, skipped, language, languageRead);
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
  // A search that found releases and could play none is asked again, twice at most and not for long,
  // unless the viewer picked a release or this is a guest, who plays what the host plays. The server
  // puts what just failed at the back, so each ask reaches other releases.
  // One search is one episode, release, list of what failed and language: a new one starts the count and the clock over.
  const search = JSON.stringify([id, partyRelease ?? pick?.release.id ?? heldRelease, skipped, language]);
  const [retried, setRetried] = useState({ search: "", count: 0 });
  const retries = retried.search === search ? retried.count : 0;
  const searchStarted = useRef({ search: "", at: 0 });
  if (searchStarted.current.search !== search) searchStarted.current = { search, at: Date.now() };
  const pinned = Boolean(partyRelease ?? pick ?? heldRelease);
  const failedWithRetry = Boolean(link && !link.available && link.retry) && !pinned && !guest;
  const mayRetry = failedWithRetry && retries < AUTO_RETRIES && Date.now() - searchStarted.current.at < RETRY_BUDGET;
  // An ask that ended in an error is not waited for: the error card has its own button.
  const retrying = failedWithRetry && !stream.isError && (mayRetry || stream.isFetching);
  const { refetch, dataUpdatedAt } = stream;
  // Each failed answer is followed by one more ask, however often this runs before the ask begins.
  const askedAfter = useRef(0);
  useEffect(() => {
    if (!mayRetry || stream.isFetching || !id || askedAfter.current === dataUpdatedAt) return;
    askedAfter.current = dataUpdatedAt;
    setRetried((was) => ({ search, count: (was.search === search ? was.count : 0) + 1 }));
    events.versionSwitched({ reason: "none_played", tries: retries + 1 });
    void refetch();
  }, [mayRetry, stream.isFetching, id, search, retries, refetch, dataUpdatedAt]);

  const searching = stream.isLoading || stream.isIdle || retrying;
  const stuck = stream.isError || (!searching && !link?.available) || error !== null;
  // The screens that say a title cannot be played (what failed, not the message).
  const errorKind = stream.isError ? (stream.error instanceof ApiError && stream.error.status === 503 ? "busy" : "play_failed") : !searching && !link?.available ? "no_source" : null;
  useEffect(() => {
    if (!errorKind) return;
    events.errorShown({ place: "watch", kind: errorKind });
    if (errorKind === "no_source") events.playbackFailed({ stage: "no_source" });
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
    (release: Release, position: number, index: number) => {
      if (!id) return;
      events.versionPicked({ how: "row", position: index });
      setChoosing(null);
      setPicked({
        episode: id,
        release,
        start: position >= RESUME_AFTER ? Math.floor(position) : null,
      });
    },
    [id],
  );

  // Watching in a language plays the best version that says it, from where the viewer is. A version
  // picked before is let go, and what did not play is forgotten with it.
  const chooseLanguage = useCallback(
    (code: string | null, position: number) => {
      if (!id) return;
      setChoosing(null);
      // The language already chosen changes nothing, so a picked version stays.
      if (code === language) return;
      writeLanguage(code);
      setLanguage(code);
      events.languagePreferenceSet({ language: code ?? "any" });
      setPicked(null);
      setSkippedFor({ episode: "", releases: [] });
      setPlaybackError(null);
      setRestart({ episode: id, start: position >= RESUME_AFTER ? Math.floor(position) : null });
    },
    [id, language],
  );

  // One tap for a viewer who does not want to read a list: the version that did not play is left out
  // and the best of the rest starts, even when it was the one they picked. With no version to leave
  // out (the search found nothing that played) the same ask is made again, and the server puts what
  // failed at the back.
  const tryAnother = useCallback(() => {
    if (!id) return;
    events.versionPicked({ how: "try_another" });
    const failed = releaseId ?? pick?.release.id ?? null;
    if (failed) giveUp(failed);
    else void refetch();
    setPicked(null);
    setPlaybackError(null);
    setChoosing(null);
    // From where the player last reported, which is within a few seconds of where the viewer is.
    const position = resumeAt(id);
    setRestart({ episode: id, start: position !== null && position >= RESUME_AFTER ? Math.floor(position) : null });
  }, [id, releaseId, pick, giveUp, refetch]);

  // Whether the version playing says the language the viewer asked for. A title is only a claim, so
  // this says "says" and never promises the audio.
  const languageMatched = language !== null && !pick && !partyRelease && link?.available && link.languages !== undefined ? link.languages.includes(language) : null;
  const [noteGone, setNoteGone] = useState<string | null>(null);
  const noteFor = releaseId ?? (link?.available ? link.release : null) ?? "";
  useEffect(() => {
    if (languageMatched === null) return;
    events.languageResultShown({ result: languageMatched ? "matched" : "not_found" });
  }, [languageMatched, noteFor]);
  const languageNote = languageMatched === false && noteGone !== noteFor;
  useEffect(() => {
    if (!languageNote) return undefined;
    const timer = setTimeout(() => setNoteGone(noteFor), NOTE_FOR);
    return () => clearTimeout(timer);
  }, [languageNote, noteFor]);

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
        <SidePanel title="Versions" onClose={() => setChoosing(null)} className="sm:bottom-4 sm:top-14">
          <Sources
            id={id}
            picked={null}
            playedTitle={null}
            language={language}
            from={searching ? "waiting" : "error_card"}
            onLanguage={(code) => chooseLanguage(code, 0)}
            onPick={(release, index) => choose(release, 0, index)}
          />
        </SidePanel>
      )}
    </div>
  );

  if (searching) {
    return status(
      <StateCard
        title={pick ? "Finding this version" : "Finding a version that plays"}
        detail={retrying ? "That one did not start. Trying another version." : "This can take up to a minute."}
      >
        <Spinner />
        {!guest && (
          <Button look="secondary" onClick={() => setChoosing(id ?? null)}>
            Choose a version
          </Button>
        )}
      </StateCard>,
    );
  }

  // Retrying the same version rarely helps, so a different one leads; the episodes either side are
  // plain text links.
  const ways = (retry: () => void, retryLabel: string) =>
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
        <Button onClick={retry}>{retryLabel}</Button>
        <Button look="secondary" onClick={() => setChoosing(id ?? null)}>
          Choose a version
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
        {ways(() => stream.refetch(), "Try again")}
      </StateCard>,
    );
  }

  if (!link?.available) {
    // `retry` means releases were found and none played. A guest never asks again alone, and a
    // pinned release is the only try there is.
    const retryCard = Boolean(link?.retry) && !guest;
    const triedMany = retryCard && !pick;
    return status(
      <StateCard
        eyebrow={retryCard ? "Could not start" : "No signal"}
        tone="trouble"
        title={triedMany ? "We could not start this" : retryCard ? "That version did not start" : "Nothing playable yet"}
        detail={
          triedMany
            ? "We tried several versions and none of them played. This is usually a busy time for this title."
            : retryCard
              ? "Try another one, or choose from the list."
              : link?.reason || "No version answered for this title. Try again later."
        }
      >
        {ways(retryCard ? tryAnother : () => stream.refetch(), retryCard ? "Try another version" : "Try again")}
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
          // A file this browser cannot decode, or one that shows no picture, gives way to the next best
          // release, unless the viewer picked it or this is a guest, who plays what the host plays.
          if (unplayable && !guest && !pick && releaseId && skipped.length < SOURCE_TRIES && Date.now() - linkedAt.current <= SWITCH_WITHIN) {
            events.versionSwitched({ reason: message === SLOW_START_MESSAGE ? "slow" : "failed", tries: skipped.length + 1 });
            giveUp(releaseId);
            return;
          }
          if (id) setPlaybackError({ id, message });
        }}
        // A picture means whatever stopped it is over, such as a slow start that was only slow.
        onStarted={() => setPlaybackError(null)}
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
                  language={language}
                  from="player"
                  onLanguage={(code) => {
                    close();
                    chooseLanguage(code, position());
                  }}
                  onPick={(release, index) => {
                    close();
                    // The one already playing is not started over.
                    if (release.id !== pick?.release.id && (pick || release.title !== link.release)) choose(release, position(), index);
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
      {(error || languageNote) && (
        <div className="fixed inset-x-0 bottom-28 z-[70] mx-auto flex w-fit max-w-[90vw] items-center gap-3 material-panel rounded-xl px-4 py-2 text-sm text-dim shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]">
          <p>{error ?? `No version says ${languageName(language ?? "")}. Playing the best one.`}</p>
          {error && !guest && (
            <Button look="secondary" onClick={tryAnother}>
              Try another version
            </Button>
          )}
        </div>
      )}
    </>
  );
}
