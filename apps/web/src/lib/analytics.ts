import type { PostHog } from "posthog-js";

/**
 * Product analytics, through PostHog. Nothing here may break the page, and with no project token
 * (local development, a build without one) nothing is sent: `instrumentation-client.ts` then never
 * starts PostHog, and these calls do nothing.
 *
 * PostHog is a large script, so it is loaded after the page is ready, not with it. Calls made before
 * it arrives wait in a short list and run in order once it has.
 */
type Call = (posthog: PostHog) => void;

let client: PostHog | null = null;
const waiting: Call[] = [];
const MOST_WAITING = 30;

/** Called once PostHog has started: runs what was asked of it meanwhile. */
export function analyticsReady(posthog: PostHog) {
  client = posthog;
  for (const call of waiting.splice(0)) call(posthog);
}

function withClient(call: Call) {
  if (client) call(client);
  else if (waiting.length < MOST_WAITING) waiting.push(call);
}

export function track(event: string, properties?: Record<string, string | number | boolean | null>) {
  withClient((posthog) => {
    try {
      if (posthog.__loaded && !posthog.has_opted_out_capturing() && navigator.doNotTrack !== "1") {
        // PostHog's ambient page URL includes the watch/media identity. Explicit nulls override it
        // for playback metrics; measurements must never become a viewing-history record.
        const safe = event.startsWith("playback_") ? { ...properties, $current_url: null, $pathname: null,
          $referrer: null, $referring_domain: null, $geoip_disable: true } : properties;
        posthog.capture(event, safe);
      }
    } catch {
      // Analytics never gets in the way of watching something.
    }
  });
}

/** Reports an error the page caught itself, so it appears in PostHog's error tracking. */
export function reportError(error: unknown, properties?: Record<string, string | number | boolean | null>) {
  withClient((posthog) => {
    try {
      if (posthog.__loaded && !posthog.has_opted_out_capturing() && navigator.doNotTrack !== "1") posthog.captureException(error, properties);
    } catch {
      // As above.
    }
  });
}
