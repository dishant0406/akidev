import { NextResponse } from "next/server";

import { latestDownloads, type Platform } from "@/lib/desktop-release";

/**
 * One click to the installer: /download/windows and /download/mac send the browser straight to the
 * newest file, so a button can start a download with no page in between. If GitHub does not
 * answer, or the release has no file, the visitor lands on the download page instead.
 */
export async function GET(request: Request, { params }: { params: Promise<{ platform: string }> }) {
  const { platform } = await params;
  if (platform !== "windows" && platform !== "mac") return NextResponse.redirect(new URL("/download", request.url));
  const download = (await latestDownloads())[platform as Platform];
  const file = download?.url.includes("/releases/download/") ? download.url : null;
  return NextResponse.redirect(file ?? new URL("/download", request.url));
}
