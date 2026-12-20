import type { Metadata, Viewport } from "next";
import { headers } from "next/headers";
import "./globals.css";

import Footer from "@/components/footer";
import InstallPrompt from "@/components/install-prompt";
import PartyFollower from "@/components/party-follower";
import ServiceWorker from "@/components/service-worker";
import TopBar from "@/components/topbar";
import { Toaster } from "@/components/ui/sonner";
import { SITE_DOMAIN, isAppHost } from "@/constants/site";
import { SPLASH_IMAGES } from "@/constants/splash";
import { getScreens } from "@/lib/api-server";
import { appFont, titleFont } from "@/lib/fonts";
import PartyProvider from "@/providers/party";
import QueryProvider from "@/providers/query-provider";
import ScreensProvider from "@/providers/screens";

// The Akidev mark: the vector for browsers that take one, the .ico for those that do not, and
// a 180px PNG for a home screen.
const TITLE = "Akidev | Anime, series and films";
const DESCRIPTION = "Browse and stream anime, series and films from one place.";

const metadata: Metadata = {
  applicationName: "Akidev",
  metadataBase: new URL(`https://${SITE_DOMAIN}`),
  title: TITLE,
  description: DESCRIPTION,
  icons: {
    icon: [
      { url: "/icon.svg", type: "image/svg+xml" },
      { url: "/favicon.ico", sizes: "any" },
    ],
    apple: "/apple-touch-icon.png",
  },
  openGraph: { type: "website", siteName: "Akidev", title: TITLE, description: DESCRIPTION },
  twitter: { card: "summary", title: TITLE, description: DESCRIPTION },
};

// The installed app is the site, so what it needs (the manifest, the iPhone start picture) is left
// off the phone app's landing host, which is a page of the store app and not a place to install from.
export async function generateMetadata(): Promise<Metadata> {
  if (isAppHost((await headers()).get("host"))) return metadata;
  return {
    ...metadata,
    manifest: "/manifest.webmanifest",
    appleWebApp: { capable: true, title: "Akidev", statusBarStyle: "black-translucent", startupImage: SPLASH_IMAGES },
    // iOS reads this older name for the start picture, and Next writes only the newer one.
    // "build" is read by the service worker: it keeps a page only if it was built with the worker.
    other: { "apple-mobile-web-app-capable": "yes", build: process.env.NEXT_PUBLIC_BUILD_ID ?? "dev" },
  };
}

// viewport-fit=cover lets the page reach the screen's edges, and the bars keep clear with the safe-area padding in globals.css.
export const viewport: Viewport = { themeColor: "#0c0b0a", colorScheme: "dark", viewportFit: "cover" };

// The tabs come from the API, which is not running while the site is built, so no page is built ahead.
export const dynamic = "force-dynamic";

export default async function RootLayout({ children }: { children: React.ReactNode }) {
  // The phone app's landing page is a page of its own: no top bar, no footer, and nothing that asks the API.
  const landing = isAppHost((await headers()).get("host"));
  // The tabs, sorts and genres, for every page.
  const screens = landing ? null : await getScreens();
  return (
    <html lang="en" className={`${appFont.variable} ${titleFont.variable}`} data-landing={landing ? "" : undefined}>
      <body className="min-h-screen max-w-[100vw] overflow-x-hidden bg-canvas font-sans text-ink antialiased">
        {landing ? (
          <main>{children}</main>
        ) : (
          <QueryProvider>
            <ScreensProvider screens={screens}>
              <PartyProvider>
                <TopBar />
                <main className="min-h-[70vh] pt-[var(--top)]">{children}</main>
                <Footer />
                <PartyFollower />
                <InstallPrompt />
              </PartyProvider>
            </ScreensProvider>
            <Toaster />
            <ServiceWorker />
          </QueryProvider>
        )}
      </body>
    </html>
  );
}
