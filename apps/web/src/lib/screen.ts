/** Keeps the screen on until the returned function is called. Does nothing in a browser with no wake lock. */
export function keepScreenOn(): () => void {
  let lock: WakeLockSentinel | undefined;
  let released = false;

  const take = async () => {
    try {
      const taken = await navigator.wakeLock?.request("screen");
      if (released) void taken?.release();
      else lock = taken;
    } catch {
      // Refused, for instance with a low battery: the screen may sleep, and the film plays on.
    }
  };
  // The browser lets go of the lock when the page is hidden, so it is taken again when the page is back.
  const pageShown = () => {
    if (document.visibilityState === "visible" && !released) void take();
  };

  document.addEventListener("visibilitychange", pageShown);
  void take();
  return () => {
    released = true;
    document.removeEventListener("visibilitychange", pageShown);
    void lock?.release();
  };
}

/** Turns the phone's screen to landscape until the returned function is called. Only Android browsers allow it. */
export function lockLandscape(): () => void {
  // TypeScript's DOM types do not list `lock`, because some browsers do not have it.
  const orientation = screen.orientation as (ScreenOrientation & { lock?: (to: string) => Promise<void> }) | undefined;
  orientation?.lock?.("landscape").catch(() => {});
  return () => orientation?.unlock?.();
}
