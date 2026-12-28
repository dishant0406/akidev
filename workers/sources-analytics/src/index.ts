import { env } from "cloudflare:workers";

// Counts each read of Akidev's source list. The app reads the list when it starts and when it comes back to the front, so this is a count of app opens
// (only for people who added the list). The answer is the list itself, unchanged; the count is sent after it.
const COUNTED = "/read/v1/index.json";

async function count(request: Request) {
  await fetch("https://us.i.posthog.com/capture/", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      api_key: env.POSTHOG_TOKEN,
      event: "sources_index_fetched",
      // A new random id each time: nobody is followed, and no person is created.
      distinct_id: crypto.randomUUID(),
      properties: {
        $process_person_profile: false,
        // The request to PostHog comes from Cloudflare, so its own guess of the place would be wrong.
        $geoip_disable: true,
        country: request.cf?.country,
        user_agent: request.headers.get("user-agent"),
      },
    }),
  }).catch(() => {});
}

export default {
  async fetch(request, _env, ctx) {
    if (request.method === "GET" && new URL(request.url).pathname === COUNTED) ctx.waitUntil(count(request));
    return fetch(request);
  },
} satisfies ExportedHandler;
