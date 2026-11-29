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

/** What the add sheet shows of a source list: enough to look like the app's own sheet. */
export type ListPreview = {
  name: string;
  /** The list names a signing key, so the app can tell if it changes hands. */
  protected: boolean;
  sources: { id: string; name: string; languages: string; adult: boolean }[];
};

/** Reads the parts of a list's index the sheet needs. Anything that is not an index gives null. */
export function readList(index: unknown): ListPreview | null {
  const list = index as { schema?: unknown; name?: unknown; key?: unknown; sources?: unknown } | null;
  if (!list || list.schema !== 1 || typeof list.name !== "string" || !Array.isArray(list.sources)) return null;
  const sources = list.sources.flatMap((item: { id?: unknown; name?: unknown; lang?: unknown; nsfw?: unknown }) =>
    typeof item?.id === "string" && typeof item.name === "string"
      ? [{ id: item.id, name: item.name, languages: Array.isArray(item.lang) ? item.lang.join(", ").toUpperCase() : "", adult: item.nsfw === true }]
      : [],
  );
  return { name: list.name, protected: typeof list.key === "string", sources };
}
