import type { MetadataRoute } from "next";
import { headers } from "next/headers";

import { APP_HOST, SITE_DOMAIN, isAppHost } from "@/constants/site";

/**
 * Crawlers may read the pages of the site, but not the player: every /watch page starts work on the
 * server, and a crawler opening thousands of them (as one did in November) only costs that work.
 * Each host names its own sitemap.
 */
export default async function robots(): Promise<MetadataRoute.Robots> {
  const app = isAppHost((await headers()).get("host"));
  return {
    rules: app ? { userAgent: "*", allow: "/" } : { userAgent: "*", allow: "/", disallow: ["/watch/", "/search"] },
    sitemap: `https://${app ? APP_HOST : SITE_DOMAIN}/sitemap.xml`,
  };
}
