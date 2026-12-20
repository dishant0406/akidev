"use client";

import { X } from "lucide-react";
import { useEffect, useState } from "react";

import { events } from "@/lib/analytics-events";
import { desktopSystem, offerDismissedLately, rememberOfferDismissed, type DesktopSystem } from "@/lib/installed";
import { useParty } from "@/providers/party";

// A short wait is normal (a seek, a first buffer), so the line comes only when the wait goes on.
const SHOW_AFTER = 3_000;

/**
 * One quiet line under the "Buffering" message of the player, on a Windows PC or a Mac: the desktop
 * app plays straight from the viewer's own computer. It is mounted with the message, so each wait
 * gets its own line, and it goes when the wait ends. The link starts the installer, and a download does not leave the page, so the film keeps going.
 */
export default function DesktopHint() {
  const party = useParty();
  const [system, setSystem] = useState<DesktopSystem | null>(null);
  const [late, setLate] = useState(false);

  useEffect(() => {
    if (offerDismissedLately()) return;
    void desktopSystem().then(setSystem);
    const timer = setTimeout(() => setLate(true), SHOW_AFTER);
    return () => clearTimeout(timer);
  }, []);

  const visible = system !== null && late && party.role === "none";
  useEffect(() => {
    if (visible) events.installPromptAction({ action: "shown", via: "desktop_stall" });
  }, [visible]);
  if (!visible) return null;

  return (
    <p className="pointer-events-auto flex items-center gap-1.5 text-[13px] text-dim">
      Slow? The desktop app plays straight from your computer.
      <a
        href={`/download/${system.toLowerCase()}`}
        onClick={() => {
          events.installPromptAction({ action: "accepted", via: "desktop_stall" });
          events.downloadClicked({ platform: system.toLowerCase(), from: "desktop_stall" });
          rememberOfferDismissed();
          setSystem(null);
        }}
        className="font-medium text-ink underline decoration-ink/30 underline-offset-4 transition-colors hover:decoration-ink"
      >
        Get it for {system}
      </a>
      <button
        type="button"
        aria-label="Hide this"
        onClick={() => {
          events.installPromptAction({ action: "dismissed", via: "desktop_stall" });
          rememberOfferDismissed();
          setSystem(null);
        }}
        className="grid size-6 cursor-pointer place-items-center rounded-md text-faint transition-colors hover:text-ink"
      >
        <X className="size-3.5" />
      </button>
    </p>
  );
}
