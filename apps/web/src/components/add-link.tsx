import type { Metadata, Viewport } from "next";

import { CopyButton } from "@/components/copy-button";
import { StoreButton } from "@/components/store-button";
import { type AddKind, addressOf, appLink } from "@/lib/add-link";

/** The page behind a link that adds a repository or a source. It never reads the address: it only hands it to the app. */
export const viewport: Viewport = { themeColor: "#ffffff", colorScheme: "light" };
export const addMetadata: Metadata = { title: "Add to Akidev", robots: { index: false, follow: false } };

const WORDS = {
  repository: { title: "Add this source list to Akidev", what: "a source list" },
  source: { title: "Add this source to Akidev", what: "a source" },
};

export function AddLink({ kind, params }: { kind: AddKind; params: { url?: string | string[]; source?: string | string[] } }) {
  const address = addressOf(params.url);
  const source = typeof params.source === "string" && params.source.trim() ? params.source.trim() : undefined;
  const { title, what } = WORDS[kind];
  return (
    <div className="gutter mx-auto flex min-h-screen max-w-[34rem] flex-col justify-center py-16">
      <h1 className="text-balance font-sans text-[clamp(1.75rem,5vw,2.5rem)] font-semibold leading-[1.1] tracking-[-0.02em] text-ink">
        {address ? title : "This link is not complete"}
      </h1>
      {address ? (
        <>
          <p className="mt-4 text-[17px] leading-[1.6] text-dim">
            It adds {what} from <strong className="text-ink">{new URL(address).host}</strong>. Akidev shows what it offers first. Nothing is added until you tap Add.
          </p>
          <a
            href={appLink(kind, address, source)}
            className="mt-8 inline-flex h-[52px] items-center justify-center rounded-md bg-ink px-6 text-[17px] font-semibold text-canvas transition-transform duration-150 ease-out active:scale-[0.96]"
          >
            Open in Akidev
          </a>
          <h2 className="mt-12 text-[15px] font-semibold text-ink">Do not have the app?</h2>
          <div className="mt-3 grid grid-cols-2 gap-3 sm:flex">
            <StoreButton store="ios" />
            <StoreButton store="android" />
          </div>
          <h2 className="mt-12 text-[15px] font-semibold text-ink">Or add it yourself</h2>
          <p className="mt-1 text-[15px] leading-6 text-dim">Copy the link. In Akidev, open Sources, tap +, and paste it.</p>
          <code className="mt-3 block break-all rounded-md border border-line px-3 py-2.5 text-[13px] leading-5 text-ink">{address}</code>
          <CopyButton text={address} />
        </>
      ) : (
        <p className="mt-4 text-[17px] leading-[1.6] text-dim">Ask whoever shared it for a new link.</p>
      )}
    </div>
  );
}
