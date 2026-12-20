import { latestDownloads, type Platform } from "@/lib/desktop-release";

/**
 * One click to the installer: /download/windows and /download/mac send the browser straight to the
 * newest file, so a button can start a download with no page in between. If GitHub does not
 * answer, or the release has no file, the visitor lands on the download page instead. The address is
 * relative because behind the proxy the request's own address is the server's inside one.
 */
export async function GET(_request: Request, { params }: { params: Promise<{ platform: string }> }) {
  const { platform } = await params;
  const download = platform === "windows" || platform === "mac" ? (await latestDownloads())[platform as Platform] : null;
  const file = download?.url.includes("/releases/download/") ? download.url : "/download";
  return new Response(null, { status: 307, headers: { Location: file } });
}
