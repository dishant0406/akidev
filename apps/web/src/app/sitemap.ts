import type { MetadataRoute } from "next";
import { headers } from "next/headers";

import { APP_HOST, SITE_DOMAIN, isAppHost } from "@/constants/site";

/** The landing page's host has one page. The site lists its home page and its three catalogue pages. */
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  if (isAppHost((await headers()).get("host"))) return [{ url: `https://${APP_HOST}/`, changeFrequency: "monthly", priority: 1 }];
  return [
    { url: `https://${SITE_DOMAIN}/`, changeFrequency: "daily", priority: 1 },
    ...["films", "series", "anime"].map((kind) => ({ url: `https://${SITE_DOMAIN}/${kind}`, changeFrequency: "daily" as const, priority: 0.8 })),
  ];
}
