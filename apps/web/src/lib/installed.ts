/** True when the site was opened from the Home Screen as an app, not in a browser tab. */
export function isInstalled(): boolean {
  return matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;
}

/** Sent on the window when a new version of the app is waiting, so the install card can step aside. */
export const UPDATE_WAITING = "akidev-update-waiting";
