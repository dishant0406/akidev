"use client";

import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { toast } from "sonner";

import { events } from "@/lib/analytics-events";
import { isInstalled, UPDATE_WAITING } from "@/lib/installed";

/**
 * Starts the service worker (worker/sw.js), counts how the site was opened, and tells the viewer
 * when a new version of the app is waiting. Draws nothing itself.
 */
export default function ServiceWorker() {
  const pathname = usePathname();
  const [waiting, setWaiting] = useState<ServiceWorker | null>(null);

  useEffect(() => {
    events.webAppOpened({ displayMode: isInstalled() ? "installed" : "browser" });
    // Not in development: the worker would keep old scripts and hide changes.
    if (process.env.NODE_ENV !== "production" || !("serviceWorker" in navigator)) return;
    // Switched off (see app/sw.js/route.ts): the worker that a phone has is asked to look for the one that
    // removes it. Registering again here would bring it back, and it would remove itself again, and so on.
    if (process.env.NEXT_PUBLIC_SERVICE_WORKER === "off") {
      void navigator.serviceWorker.getRegistration().then((found) => found?.update());
      return;
    }

    let registration: ServiceWorkerRegistration | undefined;
    // A worker that is waiting while another one runs is a new version. With no worker running, it is the first one.
    const wait = (worker: ServiceWorker) => {
      if (!navigator.serviceWorker.controller) return;
      events.appUpdateAction({ action: "shown" });
      // The install card makes room: both sit above the tab bar.
      window.dispatchEvent(new Event(UPDATE_WAITING));
      setWaiting(worker);
    };
    const watchInstall = (worker: ServiceWorker | null) => {
      worker?.addEventListener("statechange", () => worker.state === "installed" && wait(worker));
    };
    // Registering again does not look for a new worker, and a browser looks by itself only once a day. So the
    // page looks when it opens, and each time an installed app that stayed open for days comes back to the front.
    const lookForUpdate = () => document.visibilityState === "visible" && registration?.update().catch(() => {});
    navigator.serviceWorker.register("/sw.js", { scope: "/", updateViaCache: "none" }).then((found) => {
      registration = found;
      if (found.waiting) wait(found.waiting);
      // Registering already starts a look for a new worker, so one may be installing before we listen.
      watchInstall(found.installing);
      found.addEventListener("updatefound", () => watchInstall(found.installing));
      lookForUpdate();
    }, () => {});
    document.addEventListener("visibilitychange", lookForUpdate);
    return () => document.removeEventListener("visibilitychange", lookForUpdate);
  }, []);

  // Not in the middle of a film: a reload there would stop it.
  const watching = pathname.startsWith("/watch");
  useEffect(() => {
    if (!waiting || watching) return;
    const apply = () => {
      events.appUpdateAction({ action: "applied" });
      navigator.serviceWorker.addEventListener("controllerchange", () => location.reload(), { once: true });
      waiting.postMessage("update");
    };
    const id = toast("A new version is ready", { duration: Infinity, action: { label: "Reload", onClick: apply } });
    return () => {
      toast.dismiss(id);
    };
  }, [waiting, watching]);

  return null;
}
