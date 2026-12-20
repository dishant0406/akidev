import type { MetadataRoute } from "next";

// The colours are the canvas of globals.css as hex, because a manifest cannot use a CSS variable.
const manifest: MetadataRoute.Manifest = {
  id: "/",
  name: "Akidev",
  short_name: "Akidev",
  description: "Browse and stream anime, series and films from one place.",
  start_url: "/",
  scope: "/",
  display: "standalone",
  background_color: "#0c0b0a",
  theme_color: "#0c0b0a",
  icons: [
    { src: "/icons/icon-192.png", sizes: "192x192", type: "image/png", purpose: "any" },
    { src: "/icons/icon-512.png", sizes: "512x512", type: "image/png", purpose: "any" },
    { src: "/icons/icon-maskable-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
  ],
  // Android shows these in its install sheet.
  screenshots: [
    { src: "/screenshots/home.jpg", sizes: "780x1688", type: "image/jpeg", form_factor: "narrow", label: "The home page" },
    { src: "/screenshots/catalogue.jpg", sizes: "780x1688", type: "image/jpeg", form_factor: "narrow", label: "A catalogue" },
    { src: "/screenshots/title.jpg", sizes: "780x1688", type: "image/jpeg", form_factor: "narrow", label: "A title" },
  ],
  shortcuts: [
    { name: "Anime", url: "/anime", icons: [{ src: "/icons/icon-192.png", sizes: "192x192", type: "image/png" }] },
    { name: "Series", url: "/series", icons: [{ src: "/icons/icon-192.png", sizes: "192x192", type: "image/png" }] },
    { name: "Films", url: "/films", icons: [{ src: "/icons/icon-192.png", sizes: "192x192", type: "image/png" }] },
  ],
};

export const dynamic = "force-static";

export function GET() {
  return Response.json(manifest, { headers: { "Content-Type": "application/manifest+json" } });
}
