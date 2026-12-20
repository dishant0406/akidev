/** True when the site was opened from the Home Screen as an app, not in a browser tab. */
export function isInstalled(): boolean {
  return matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;
}

/** Sent on the window when a new version of the app is waiting, so the install card can step aside. */
export const UPDATE_WAITING = "akidev-update-waiting";

const DISMISSED_KEY = "akidev.install-dismissed";
const ASK_AGAIN_AFTER = 30 * 24 * 60 * 60 * 1000;

/** True if the viewer said "Not now" to an offer of an app in the last 30 days. Every offer respects it. */
export function offerDismissedLately(): boolean {
  try {
    return Date.now() - Number(localStorage.getItem(DISMISSED_KEY)) < ASK_AGAIN_AFTER;
  } catch {
    return false;
  }
}

export function rememberOfferDismissed() {
  try {
    localStorage.setItem(DISMISSED_KEY, String(Date.now()));
  } catch {
    // Not remembered: it is asked again next time.
  }
}

export type DesktopSystem = "Windows" | "Mac";

/** The desktop app exists for Windows and for Macs with Apple silicon. Anything else (a phone, an iPad, Linux) gets no offer. */
export async function desktopSystem(): Promise<DesktopSystem | null> {
  const agent = navigator.userAgent;
  if (/windows nt/i.test(agent)) return "Windows";
  if (!/macintosh/i.test(agent) || navigator.maxTouchPoints > 1) return null;
  // Chrome can say which chip a Mac has, Safari cannot. A Mac known to be Intel gets no offer, because the app would not run.
  const hints = (navigator as { userAgentData?: { getHighEntropyValues?: (names: string[]) => Promise<{ architecture?: string }> } }).userAgentData;
  const chip = await hints?.getHighEntropyValues?.(["architecture"]).catch(() => undefined);
  return chip?.architecture === "x86" ? null : "Mac";
}
