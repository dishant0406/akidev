"use client";

import { Plus } from "lucide-react";
import { useEffect, useState } from "react";

import { APP_STORE_URL, PLAY_STORE_URL, SOURCES_URL } from "@/constants/site";
import { events } from "@/lib/analytics-events";

const STORES = {
  ios: { small: "Download on the", name: "App Store", href: APP_STORE_URL },
  android: { small: "Get it on", name: "Google Play", href: PLAY_STORE_URL },
};

/** The Apple mark (Simple Icons, CC0). */
function AppleMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-7 shrink-0" fill="currentColor" aria-hidden>
      <path d="M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701" />
    </svg>
  );
}

/** A play triangle cut into four facets, drawn in one colour. */
function PlayMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-7 shrink-0" aria-hidden>
      <path
        fill="currentColor"
        d="M5.2 2.6c-.5.3-.8.8-.8 1.5v15.8c0 .7.3 1.2.8 1.5.5.3 1.1.2 1.7-.1l13.6-7.9c.5-.3.8-.8.8-1.3s-.3-1-.8-1.3L6.9 2.7c-.6-.3-1.2-.4-1.7-.1z"
      />
      <path d="M4.5 3.4 13.1 12l-8.6 8.6M13.1 12l2.9-2.9M13.1 12l2.9 2.9" fill="none" stroke="rgb(var(--ink))" strokeWidth=".7" strokeLinejoin="round" />
    </svg>
  );
}

const BUTTON =
  "inline-flex h-[52px] items-center justify-center gap-2.5 rounded-md bg-ink pl-3 pr-3.5 text-canvas transition-[transform,background-color] duration-150 ease-out active:scale-[0.96] motion-reduce:transition-none sm:gap-3 sm:pl-4 sm:pr-5 [@media(hover:hover)]:hover:bg-ink/85";

const isPaidVisit = () => new URLSearchParams(location.search).get("utm_medium") === "paid";

/** Google Play shows installs by this tag in Play Console. An ad visit keeps its own source and campaign; any other visit is tagged as the site. */
function playReferrer() {
  const page = new URLSearchParams(location.search);
  const tag = new URLSearchParams(
    isPaidVisit()
      ? { utm_source: page.get("utm_source") ?? "ad", utm_medium: "paid", utm_campaign: page.get("utm_campaign") ?? "" }
      : { utm_source: "akidev_web", utm_medium: "landing" },
  );
  return tag.toString();
}

/** Which phone this is, known after the page has loaded (until then, and on a computer, null). */
function usePhone(): keyof typeof STORES | null {
  const [phone, setPhone] = useState<keyof typeof STORES | null>(null);
  useEffect(() => {
    const ua = navigator.userAgent;
    setPhone(/Android/i.test(ua) ? "android" : /iPhone|iPad|iPod/i.test(ua) ? "ios" : null);
  }, []);
  return phone;
}

/** A link to the app in one of its two stores. A phone is shown only its own store. It tells the site's own counter which store was asked for, and from which part of the page. */
export function StoreButton({ store, from }: { store: keyof typeof STORES; from: "top" | "bottom" }) {
  const { small, name, href } = STORES[store];
  const phone = usePhone();
  if (phone && phone !== store) return null;
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener"
      onClick={(event) => {
        events.downloadClicked({ platform: store, from });
        if (store === "android") event.currentTarget.href = `${href}&referrer=${encodeURIComponent(playReferrer())}`;
        // App Store Connect shows installs by this campaign name (Analytics, Campaigns). "pt" is our App Analytics provider token.
        if (store === "ios") event.currentTarget.href = `${href}?pt=129624645&ct=${isPaidVisit() ? "meta_ads" : "web_landing"}&mt=8`;
      }}
      className={BUTTON}
    >
      {store === "ios" ? <AppleMark /> : <PlayMark />}
      <span className="flex flex-col text-left leading-none">
        <span className="whitespace-nowrap text-[11px] font-medium opacity-75">{small}</span>
        <span className="mt-1 whitespace-nowrap text-[17px] font-semibold tracking-[-0.01em] sm:text-[19px]">{name}</span>
      </span>
    </a>
  );
}

/** For a phone that has Akidev already: opens the add page with Akidev's own list of sources filled in. It is a quiet link so the store buttons stay the one main step. */
export function SourcesButton() {
  return (
    <a
      href={`/add?url=${encodeURIComponent(SOURCES_URL)}`}
      onClick={() => events.addSourcesClicked()}
      className="mx-auto inline-flex min-h-11 items-center gap-1.5 text-[15px] text-dim max-[359px]:text-[14px] underline decoration-ink/30 underline-offset-4 transition-colors hover:text-ink hover:decoration-ink"
    >
      <Plus aria-hidden className="size-4 shrink-0" strokeWidth={2.25} />
      Already installed? Add Akidev sources
    </a>
  );
}

/** Instagram and Facebook open links in their own small browser, where store links can fail. Says so, and how to leave. */
export function InAppBrowserNotice() {
  const [app, setApp] = useState<string | null>(null);
  useEffect(() => {
    const ua = navigator.userAgent;
    const found = /Instagram/i.test(ua) ? "Instagram" : /FBAN|FBAV|FB_IAB/i.test(ua) ? "Facebook" : null;
    setApp(found);
    if (found) events.inAppBrowserSeen({ app: found });
  }, []);
  if (!app) return null;
  return (
    <p role="note" className="mx-auto mt-3 max-w-[22rem] rounded-md bg-surface px-3 py-2 text-center text-[13px] leading-5 text-dim">
      You are in the {app} browser. If the store does not open, tap the ⋯ menu, then Open in browser.
    </p>
  );
}
