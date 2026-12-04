"use client";

import { Archive, BatteryFull, BookText, House, Inbox, LayoutGrid, Wifi } from "lucide-react";
import { useEffect, useState } from "react";

import { APP_STORE_URL, PLAY_STORE_URL } from "@/constants/site";
import { track } from "@/lib/analytics";
import { COVERS } from "@/lib/covers";
import { type AddKind, IOS_STORE_LINK, type ListPreview } from "@/lib/add-link";

/*
 * The page behind a link that adds a source list or a source, drawn as the app draws it: an iPhone with the app behind and the
 * add sheet rising over it. Sizes are the app's own, in points (the iPhone is 402 points wide), scaled to the phone with
 * container units. The words are the ones in content/manga/copy/sources.json.
 *
 * The phone is the whole page: it is how the page is used, as the app is used. Everything a visitor can do is in the sheet: add
 * (which opens the installed app), cancel, get the app, copy the link.
 */

const pt = (points: number) => `${((points * 100) / 402).toFixed(3)}cqw`;
const YELLOW = "#FFD21F";
const MUTED = "#6E6E73";
const MAX_ROWS = 3;

/** The iPhone 17 frame picture (also the launch film's): its size, and where its screen opening is, in the picture's own pixels. */
const FRAME = { width: 1311, height: 2708, screenX: 54, screenY: 44, screenWidth: 1204, screenHeight: 2620, screenRadius: 165 };

/** The sheet's curve in the app: a quick start and a long, soft landing. */
const SHEET_EASE = "cubic-bezier(0.32, 0.72, 0, 1)";

type Props = {
  kind: AddKind;
  host: string;
  /** The app link: opens the installed app. */
  openHref: string;
  /** The same link for Android Chrome: it falls back to Google Play by itself. */
  androidHref: string;
  /** The address the link carries, for "Copy link". */
  address: string;
  list: ListPreview | null;
};

export function AddExperience({ kind, host, openHref, androidHref, address, list }: Props) {
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);

  // The sheet rises a moment after the page is up, as it does when the app opens from a link.
  useEffect(() => {
    const timer = setTimeout(() => setOpen(true), 600);
    return () => clearTimeout(timer);
  }, []);

  const title = kind === "repository" ? "Add a source list" : "Add a source";

  return (
    <div className="relative flex h-svh items-center justify-center overflow-hidden">
      <CoverWall />
      <h1 className="sr-only">{kind === "repository" ? "Add this source list to Akidev" : "Add this source to Akidev"}</h1>
      <div
        className="relative"
        style={{
          width: "min(84vw, 24rem, calc((100svh - 2rem) / 2.066))",
          aspectRatio: `${FRAME.width} / ${FRAME.height}`,
        }}
      >
        <div
          className="absolute select-none overflow-hidden bg-white font-sans [container-type:inline-size]"
          style={{
            left: `${(FRAME.screenX / FRAME.width) * 100}%`,
            top: `${(FRAME.screenY / FRAME.height) * 100}%`,
            width: `${(FRAME.screenWidth / FRAME.width) * 100}%`,
            height: `${(FRAME.screenHeight / FRAME.height) * 100}%`,
            borderRadius: `${(FRAME.screenRadius / FRAME.screenWidth) * 100}% / ${(FRAME.screenRadius / FRAME.screenHeight) * 100}%`,
          }}
        >
          <DiscoverScreen />
          {/* With the sheet put away, tapping the screen brings it back, as opening the link again would. */}
          <button type="button" aria-label="Show the add sheet" onClick={() => setOpen(true)} className="absolute inset-0 cursor-pointer" tabIndex={open ? -1 : 0} />
          <div
            onClick={() => setOpen(false)}
            className="absolute inset-0 bg-black transition-opacity duration-[400ms] ease-out"
            style={{ opacity: open ? 0.35 : 0, pointerEvents: open ? "auto" : "none" }}
          />
          <div
            {...(open ? {} : ({ inert: true } as object))}
            className="absolute bg-white shadow-[0_-8px_40px_rgb(0_0_0/0.18)] transition-[transform,opacity] duration-[550ms] motion-reduce:!translate-y-0 motion-reduce:duration-200"
            style={{
              left: pt(8),
              right: pt(8),
              bottom: pt(8),
              borderRadius: pt(44),
              padding: `${pt(10)} ${pt(24)} ${pt(22)}`,
              transitionTimingFunction: SHEET_EASE,
              transform: open ? "translateY(0)" : "translateY(112%)",
              opacity: open ? 1 : 0,
              pointerEvents: open ? "auto" : "none",
            }}
          >
            <div className="mx-auto rounded-full" style={{ width: pt(36), height: pt(5), background: "#D1D1D6" }} />
            <div className="flex items-center" style={{ gap: pt(12), marginTop: pt(22) }}>
              {/* eslint-disable-next-line @next/next/no-img-element -- the app's mark */}
              <img src="/phone/app-icon.png" alt="" draggable={false} style={{ width: pt(36), height: pt(36), borderRadius: pt(9) }} />
              <span className="font-semibold tracking-[-0.02em] text-[#111]" style={{ fontSize: pt(26) }}>
                {title}
              </span>
            </div>

            <div style={{ marginTop: pt(16), display: "grid", gap: pt(8) }}>
              <div className="font-semibold tracking-[-0.01em] text-[#111]" style={{ fontSize: pt(19) }}>
                {list?.name ?? host}
              </div>
              {list && <div style={{ fontSize: pt(14), color: MUTED }}>From {host}</div>}
              <div style={{ fontSize: pt(14), lineHeight: 1.35, color: MUTED }}>
                {!list
                  ? "Akidev shows what this list offers before it adds anything."
                  : list.protected
                    ? "Protected. Akidev will warn you if someone else takes this list over."
                    : "Not protected. Whoever runs this link can change what it offers."}
              </div>
            </div>

            {list && list.sources.length > 0 && (
              <div style={{ marginTop: pt(14), background: "#F4F4F5", borderRadius: pt(28), padding: pt(4) }}>
                {list.sources.slice(0, MAX_ROWS).map((item) => (
                  <div key={item.id} style={{ padding: `${pt(11)} ${pt(16)}` }}>
                    <div className="font-semibold text-[#111]" style={{ fontSize: pt(16) }}>
                      {item.name}
                    </div>
                    <div style={{ fontSize: pt(13), color: MUTED }}>{item.adult ? `${item.languages} · 18+` : item.languages}</div>
                  </div>
                ))}
                {list.sources.length > MAX_ROWS && (
                  <div style={{ padding: `${pt(9)} ${pt(16)} ${pt(11)}`, fontSize: pt(13), color: MUTED }}>+ {list.sources.length - MAX_ROWS} more sources</div>
                )}
              </div>
            )}

            <div style={{ marginTop: pt(14), fontSize: pt(13), lineHeight: 1.35, color: MUTED }}>
              {kind === "repository" ? "Akidev does not provide or endorse any source list. Only add ones you trust." : "Akidev does not provide or endorse any source. Only add ones you trust."}
            </div>

            <a
              href={openHref}
              onClick={(event) => {
                track("open_in_app_clicked", { kind });
                openApp(event, openHref, androidHref);
              }}
              className="flex items-center justify-center rounded-full font-semibold text-[#141414] transition-transform duration-100 ease-out active:scale-[0.97]"
              style={{ marginTop: pt(16), height: pt(56), background: YELLOW, fontSize: pt(17), boxShadow: `0 ${pt(4)} ${pt(14)} rgb(255 210 31 / 0.35)` }}
            >
              Open in Akidev
            </a>
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="flex w-full cursor-pointer items-center justify-center font-semibold text-[#111]"
              style={{ height: pt(48), marginTop: pt(2), fontSize: pt(17) }}
            >
              Cancel
            </button>
            <div className="flex items-center justify-center" style={{ gap: pt(14), fontSize: pt(13), color: MUTED, paddingTop: pt(4) }}>
              <span>Get Akidev</span>
              <a href={APP_STORE_URL} target="_blank" rel="noopener" onClick={() => track("download_clicked", { platform: "ios", version: null, from: "add" })} className="font-semibold text-[#111] underline decoration-black/25 underline-offset-2">
                App Store
              </a>
              <a href={PLAY_STORE_URL} target="_blank" rel="noopener" onClick={() => track("download_clicked", { platform: "android", version: null, from: "add" })} className="font-semibold text-[#111] underline decoration-black/25 underline-offset-2">
                Google Play
              </a>
              <button
                type="button"
                onClick={() => {
                  track("add_link_copied", { kind });
                  navigator.clipboard.writeText(address).then(() => setCopied(true), () => {});
                }}
                className="cursor-pointer font-semibold text-[#111] underline decoration-black/25 underline-offset-2"
              >
                {copied ? "Copied" : "Copy link"}
              </button>
            </div>
          </div>
        </div>
        {/* The frame goes over the screen: its edge hides the screen's corners, and its island sits on the status bar. */}
        {/* eslint-disable-next-line @next/next/no-img-element -- the iPhone's own frame, at its own size */}
        <img src="/phone/iphone17-frame.webp" alt="" draggable={false} className="pointer-events-none absolute inset-0 size-full select-none" />
      </div>
    </div>
  );
}

/**
 * A page cannot ask the phone whether the app is installed, so it tries to open the app and uses the store if that fails.
 * Android Chrome does this itself with the intent link. Anywhere else (iPhone, or the Instagram and Facebook browsers), the page
 * waits two seconds: if it is still showing, the app did not open, so it goes to the store of this phone.
 */
function openApp(event: React.MouseEvent, openHref: string, androidHref: string) {
  const ua = navigator.userAgent;
  const android = /Android/i.test(ua);
  const ios = /iPhone|iPad|iPod/i.test(ua);
  if (!android && !ios) return; // a computer has no app to open
  event.preventDefault();
  const inAppBrowser = /Instagram|FBAN|FBAV|FB_IAB/i.test(ua);
  if (android && !inAppBrowser) {
    location.href = androidHref;
    return;
  }
  let left = false;
  const onHide = () => {
    if (document.hidden) left = true;
  };
  document.addEventListener("visibilitychange", onHide);
  location.href = openHref;
  setTimeout(() => {
    document.removeEventListener("visibilitychange", onHide);
    if (left) return;
    track("add_app_missing", { platform: android ? "android" : "ios" });
    location.href = android ? PLAY_STORE_URL : IOS_STORE_LINK;
  }, 2000);
}

/** The Discover screen behind the sheet, with made-up art: the app's own screen shows real series. */
function DiscoverScreen() {
  const tabs = [House, Archive, BookText, Inbox, LayoutGrid];
  return (
    <div className="absolute inset-0" style={{ background: "linear-gradient(150deg, #F6F6F4 0%, #F8F2D4 100%)" }}>
      <div className="font-semibold text-[#111]" style={{ position: "absolute", left: pt(46), top: pt(21), fontSize: pt(17) }}>
        9:41
      </div>
      <div className="flex items-center text-[#111]" style={{ position: "absolute", right: pt(34), top: pt(22), gap: pt(6) }}>
        <Wifi style={{ width: pt(19), height: pt(19) }} strokeWidth={2.2} />
        <BatteryFull style={{ width: pt(26), height: pt(26) }} strokeWidth={1.8} />
      </div>
      <div className="font-semibold tracking-[-0.03em] text-[#111]" style={{ position: "absolute", left: pt(20), top: pt(100), fontSize: pt(38) }}>
        Discover
      </div>
      <div style={{ position: "absolute", left: pt(20), right: pt(20), top: pt(168), height: pt(50), borderRadius: pt(25), background: "rgb(0 0 0 / 0.045)", color: MUTED, fontSize: pt(17), paddingLeft: pt(50), display: "flex", alignItems: "center" }}>
        Search Akidev
      </div>
      <div
        style={{ position: "absolute", left: pt(20), right: pt(20), top: pt(240), height: pt(300), borderRadius: pt(28), background: "linear-gradient(180deg, #7B3F98 0%, #5A2C73 55%, #1C0F26 100%)" }}
      >
        <div style={{ position: "absolute", left: pt(20), bottom: pt(20) }}>
          <div style={{ display: "inline-block", borderRadius: pt(16), background: "rgb(255 255 255 / 0.18)", color: "#fff", fontSize: pt(13), padding: `${pt(5)} ${pt(12)}` }}>Popular on Akidev</div>
          <div className="font-semibold tracking-[-0.02em] text-white" style={{ fontSize: pt(30), marginTop: pt(8) }}>
            The Open Door
          </div>
          <div className="font-semibold text-[#141414]" style={{ display: "inline-block", marginTop: pt(10), borderRadius: pt(18), background: YELLOW, fontSize: pt(14), padding: `${pt(7)} ${pt(16)}` }}>
            Read now
          </div>
        </div>
      </div>
      <div className="font-semibold text-[#111]" style={{ position: "absolute", left: pt(20), top: pt(566), fontSize: pt(20) }}>
        Continue reading
      </div>
      <div style={{ position: "absolute", left: pt(20), top: pt(604), width: pt(120), height: pt(170), borderRadius: pt(18), background: "linear-gradient(160deg,#9D8CE0,#4B3F8F)" }} />
      <div
        className="flex items-center justify-between"
        style={{ position: "absolute", left: pt(20), right: pt(20), bottom: pt(26), height: pt(70), borderRadius: pt(35), background: "rgb(255 255 255 / 0.8)", boxShadow: "0 8px 30px rgb(0 0 0 / 0.1)", padding: `0 ${pt(12)}` }}
      >
        {tabs.map((Icon, index) => (
          <span key={index} className="flex items-center justify-center" style={{ width: pt(56), height: pt(48), borderRadius: pt(20), background: index === 0 ? YELLOW : "transparent", color: index === 0 ? "#141414" : "#6E6E73" }}>
            <Icon style={{ width: pt(24), height: pt(24) }} strokeWidth={1.8} />
          </span>
        ))}
      </div>
    </div>
  );
}

const COLUMNS = 18;
const ROWS = 8;

/** A field of covers behind the phone, in columns that start at different heights. The picture is the same on every visit. */
function CoverWall() {
  return (
    <div aria-hidden className="absolute inset-0 flex justify-center gap-3 overflow-hidden bg-[#111]">
      {Array.from({ length: COLUMNS }, (_, column) => (
        <div key={column} className="flex w-[9rem] shrink-0 flex-col gap-3" style={{ marginTop: `-${(column * 67) % 170}px` }}>
          {Array.from({ length: ROWS }, (_, row) => (
            // eslint-disable-next-line @next/next/no-img-element -- small pictures, already at their size
            <img key={row} src={`/phone/covers/${COVERS[(column * 7 + row * 5 + ((column * row) % 3)) % COVERS.length]}.webp`} alt="" width={168} height={227} loading="lazy" decoding="async" draggable={false} className="aspect-[512/691] w-full rounded-lg object-cover" />
          ))}
        </div>
      ))}
      {/* Dark enough that the phone stands out, light enough that the covers still read. */}
      <div className="absolute inset-0 bg-black/45" />
    </div>
  );
}
