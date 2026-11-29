import type { Metadata, Viewport } from "next";

import { AddExperience } from "@/components/add-phone";
import { SOURCES_URL } from "@/constants/site";
import { type AddKind, type ListPreview, addressOf, appLink, readList } from "@/lib/add-link";

/** The page behind a link that adds a source list or a source: the sheet of the app, in a phone. */
export const viewport: Viewport = { themeColor: "#ffffff", colorScheme: "light" };
export const addMetadata: Metadata = { title: "Add to Akidev", robots: { index: false, follow: false } };

/**
 * What Akidev's own list offers, so the sheet shows its real name and sources. Only that one address is read here: the address in a
 * link is somebody else's, and this page must never fetch whatever a link names.
 */
async function ownList(): Promise<ListPreview | null> {
  try {
    const response = await fetch(SOURCES_URL, { next: { revalidate: 300 } });
    return response.ok ? readList(await response.json()) : null;
  } catch {
    return null;
  }
}

export async function AddLink({ kind, params }: { kind: AddKind; params: { url?: string | string[]; source?: string | string[] } }) {
  const address = addressOf(params.url);
  if (!address) {
    return (
      <div className="gutter mx-auto flex min-h-screen max-w-[34rem] flex-col justify-center py-16">
        <h1 className="text-balance font-sans text-[clamp(1.75rem,5vw,2.5rem)] font-semibold leading-[1.1] tracking-[-0.02em] text-ink">This link is not complete</h1>
        <p className="mt-4 text-[17px] leading-[1.6] text-dim">Ask whoever shared it for a new link.</p>
      </div>
    );
  }
  const source = typeof params.source === "string" && params.source.trim() ? params.source.trim() : undefined; // goes to the app in the link
  const list = kind === "repository" && address === SOURCES_URL ? await ownList() : null;
  return (
    <AddExperience kind={kind} host={new URL(address).host} openHref={appLink(kind, address, source)} address={address} list={list} />
  );
}
