"use client";

import { Button } from "@/components/button";
import { StateCard } from "@/components/states";

// The service worker (worker/sw.js) saves this page when it installs, and shows it in place of any
// page that cannot be loaded without a connection. It is a page of the site, so it looks like one.
export default function OfflinePage() {
  return (
    <StateCard eyebrow="Offline" title="No connection" detail="Connect to the internet, then try again." tone="trouble" className="min-h-[70vh]">
      <Button onClick={() => location.reload()}>Try again</Button>
    </StateCard>
  );
}
