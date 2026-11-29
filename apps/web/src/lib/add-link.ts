/** The links that add a repository or a source to the phone app. The engine reads the same links: crates/manga/src/link.rs. */

export type AddKind = "repository" | "source";

/** The address a link carries, if it is a web address the app could read: `https`, no login. */
export function addressOf(value: string | string[] | undefined): string | null {
  const text = (Array.isArray(value) ? value[0] : value)?.trim();
  if (!text) return null;
  try {
    const url = new URL(text);
    return url.protocol === "https:" && !url.username && !url.password ? text : null;
  } catch {
    return null;
  }
}

/** The link that opens the installed app, whatever the system does with the web link. */
export function appLink(kind: AddKind, address: string, source?: string): string {
  const query = new URLSearchParams({ url: address });
  if (kind === "repository" && source) query.set("source", source);
  return `akimanga://${kind === "repository" ? "add-repo" : "add-source"}?${query}`;
}
