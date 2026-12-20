"use client";

import { Share, SquarePlus } from "lucide-react";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";

import { Button } from "@/components/button";
import { events } from "@/lib/analytics-events";
import { isInstalled, UPDATE_WAITING } from "@/lib/installed";
import { useParty } from "@/providers/party";

/** What Chrome gives the page to ask the viewer to install: not in the standard types yet. */
type InstallEvent = Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: "accepted" | "dismissed" }> };

const DISMISSED_KEY = "akidev.install-dismissed";
const ASK_AGAIN_AFTER = 30 * 24 * 60 * 60 * 1000;
// Not at once: the viewer has seen what the site is first.
const SHOW_AFTER = 15_000;

function dismissedLately(): boolean {
  try {
    return Date.now() - Number(localStorage.getItem(DISMISSED_KEY)) < ASK_AGAIN_AFTER;
  } catch {
    return false;
  }
}

function onIphoneOrIpad(): boolean {
  return /iphone|ipad|ipod/i.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
}

/**
 * A card above the tab bar, on a phone, that offers to install the site as an app. Android Chrome
 * can install from a button. An iPhone has no button for it, so the card shows the steps.
 */
export default function InstallPrompt() {
  const pathname = usePathname();
  const party = useParty();
  const [android, setAndroid] = useState<InstallEvent | null>(null);
  const [iphone, setIphone] = useState(false);
  const [ready, setReady] = useState(false);
  // The "new version is ready" bar sits in the same place, so the card waits for the next visit.
  const [updateWaiting, setUpdateWaiting] = useState(false);

  useEffect(() => {
    if (isInstalled() || dismissedLately()) return;
    const timer = setTimeout(() => setReady(true), SHOW_AFTER);
    const offer = (event: Event) => {
      event.preventDefault();
      setAndroid(event as InstallEvent);
    };
    const installed = () => {
      events.installPromptAction({ action: "installed", via: "android_prompt" });
      setAndroid(null);
    };
    const makeRoom = () => setUpdateWaiting(true);
    window.addEventListener(UPDATE_WAITING, makeRoom);
    window.addEventListener("beforeinstallprompt", offer);
    window.addEventListener("appinstalled", installed);
    setIphone(onIphoneOrIpad());
    return () => {
      clearTimeout(timer);
      window.removeEventListener(UPDATE_WAITING, makeRoom);
      window.removeEventListener("beforeinstallprompt", offer);
      window.removeEventListener("appinstalled", installed);
    };
  }, []);

  const via = android ? "android_prompt" : "ios_sheet";
  const visible = ready && !updateWaiting && (android !== null || iphone) && party.role === "none" && !pathname.startsWith("/watch");
  useEffect(() => {
    if (visible) events.installPromptAction({ action: "shown", via });
  }, [visible, via]);
  if (!visible) return null;

  const close = () => {
    events.installPromptAction({ action: "dismissed", via });
    try {
      localStorage.setItem(DISMISSED_KEY, String(Date.now()));
    } catch {
      // Not remembered: it is asked again next time.
    }
    setAndroid(null);
    setIphone(false);
  };
  const install = async () => {
    if (!android) return;
    await android.prompt();
    const { outcome } = await android.userChoice;
    events.installPromptAction({ action: outcome, via });
    setAndroid(null);
  };

  return (
    <section
      aria-label="Install Akidev"
      className="material-panel fixed inset-x-3 bottom-[calc(4.5rem+env(safe-area-inset-bottom))] z-50 rounded-xl p-4 shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)] md:hidden"
    >
      <p className="font-semibold text-ink">Install Akidev</p>
      {android ? (
        <p className="mt-1 text-sm text-dim">Open it from your Home Screen, full screen, like any app.</p>
      ) : (
        <p className="mt-1 text-sm text-dim">
          Tap <Share className="inline size-4 align-text-bottom text-ink" aria-label="Share" />, then{" "}
          <SquarePlus className="inline size-4 align-text-bottom text-ink" aria-hidden /> Add to Home Screen.
        </p>
      )}
      <div className="mt-3 flex justify-end gap-2">
        <Button look="ghost" onClick={close}>
          Not now
        </Button>
        {android && <Button onClick={install}>Install</Button>}
        {!android && <Button onClick={close}>Got it</Button>}
      </div>
    </section>
  );
}
