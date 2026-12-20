"use client";

import { Share, SquarePlus, X } from "lucide-react";
import Image from "next/image";
import { usePathname } from "next/navigation";
import { useEffect, useState, type ReactNode } from "react";

import { Button, IconButton } from "@/components/button";
import { events } from "@/lib/analytics-events";
import { desktopSystem, type DesktopSystem, isInstalled, offerDismissedLately, rememberOfferDismissed, UPDATE_WAITING } from "@/lib/installed";
import { cn } from "@/lib/utils";
import { useParty } from "@/providers/party";

/** What Chrome gives the page to ask the viewer to install: not in the standard types yet. */
type InstallEvent = Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: "accepted" | "dismissed" }> };

// A moment after the page opens, so the card does not flash in before the first screen has drawn.
const SHOW_AFTER = 1_000;

function onIphoneOrIpad(): boolean {
  return /iphone|ipad|ipod/i.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
}

/**
 * A card that offers an app. On a phone it sits above the tab bar and offers to install the site as an
 * app: Android Chrome can do it from a button, and an iPhone has no button, so the card shows the steps.
 * On a Windows PC or a Mac it offers the desktop app, which is better than the site and spares our server.
 */
export default function InstallPrompt() {
  const pathname = usePathname();
  const party = useParty();
  const [android, setAndroid] = useState<InstallEvent | null>(null);
  const [iphone, setIphone] = useState(false);
  const [desktop, setDesktop] = useState<DesktopSystem | null>(null);
  const [ready, setReady] = useState(false);
  // The "new version is ready" bar sits in the same place, so the card waits for the next visit.
  const [updateWaiting, setUpdateWaiting] = useState(false);

  useEffect(() => {
    if (isInstalled() || offerDismissedLately()) return;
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
    void desktopSystem().then(setDesktop);
    return () => {
      clearTimeout(timer);
      window.removeEventListener(UPDATE_WAITING, makeRoom);
      window.removeEventListener("beforeinstallprompt", offer);
      window.removeEventListener("appinstalled", installed);
    };
  }, []);

  const via = desktop ? "desktop_card" : android ? "android_prompt" : "ios_sheet";
  const offered = desktop !== null || android !== null || iphone;
  const visible = ready && !updateWaiting && offered && party.role === "none" && !pathname.startsWith("/watch") && !(desktop && pathname.startsWith("/download"));
  useEffect(() => {
    if (visible) events.installPromptAction({ action: "shown", via });
  }, [visible, via]);
  if (!visible) return null;

  const remember = () => {
    rememberOfferDismissed();
    setAndroid(null);
    setIphone(false);
    setDesktop(null);
  };
  const close = () => {
    events.installPromptAction({ action: "dismissed", via });
    remember();
  };
  const install = async () => {
    if (!android) return;
    await android.prompt();
    const { outcome } = await android.userChoice;
    events.installPromptAction({ action: outcome, via });
    setAndroid(null);
  };

  if (desktop) {
    return (
      <Offer label="Get the desktop app" title={`Akidev for ${desktop}`} text="A native player, and downloads for offline. Free." onClose={close} desktop>
        {/* The installer starts at once: /download/windows or /download/mac sends the browser to the file. */}
        <Button
          plain
          href={`/download/${desktop.toLowerCase()}`}
          className="px-4 py-2"
          onClick={() => {
            events.installPromptAction({ action: "accepted", via });
            events.downloadClicked({ platform: desktop.toLowerCase(), from: "desktop_card" });
            remember();
          }}
        >
          Download
        </Button>
      </Offer>
    );
  }

  // An iPhone has no install button for a site, and Apple has said it will not add one, so the card
  // shows the two taps. (The share sheet that a page can open does not offer Add to Home Screen.)
  return (
    <Offer
      label="Install Akidev"
      title={android ? "Install Akidev" : "Akidev"}
      text={
        android ? (
          "Opens full screen, like an app."
        ) : (
          <>
            Tap <Share aria-label="Share" className="inline size-4 align-text-bottom text-ink" /> then{" "}
            <SquarePlus aria-hidden className="inline size-4 align-text-bottom text-ink" /> Add to Home Screen.
          </>
        )
      }
      onClose={close}
    >
      {android && (
        <Button className="px-4 py-2" onClick={install}>
          Install
        </Button>
      )}
    </Offer>
  );
}

/** The card itself, so the three offers look the same: the app's icon, two lines, one button, and a way to close. */
function Offer({ label, title, text, onClose, desktop = false, children }: { label: string; title: string; text: ReactNode; onClose: () => void; desktop?: boolean; children?: ReactNode }) {
  return (
    <section
      aria-label={label}
      className={cn(
        "material-panel fixed inset-x-3 bottom-[calc(4.5rem+env(safe-area-inset-bottom))] z-50 flex items-center gap-3 rounded-xl py-3 pl-3 pr-2 shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]",
        desktop ? "md:inset-x-auto md:bottom-6 md:right-6 md:w-[26rem]" : "md:hidden",
      )}
    >
      <Image src="/icons/icon-192.png" alt="" width={44} height={44} unoptimized className="size-11 shrink-0 rounded-lg" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-[15px] font-semibold leading-tight text-ink">{title}</p>
        <p className="mt-0.5 text-balance text-[13px] leading-snug text-dim">{text}</p>
      </div>
      {children}
      <IconButton label="Not now" onClick={onClose} className="size-8 shrink-0 text-faint">
        <X className="size-4" />
      </IconButton>
    </section>
  );
}
