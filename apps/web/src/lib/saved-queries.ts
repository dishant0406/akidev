import { dehydrate, type DehydrateOptions, type QueryClient } from "react-query";
import { persistQueryClient, type PersistedClient } from "react-query/persistQueryClient-experimental";

import { QUERY_KEYS } from "@/query/keys";

// What is kept on the phone: the catalogue pages, so moving between pages draws at once while the
// fresh copy is asked for. Never a play, a list of versions or a search: those are for one moment.
export const SAVED = [QUERY_KEYS.HOME, QUERY_KEYS.CATALOGUE, QUERY_KEYS.DETAIL];
const DAY = 24 * 60 * 60 * 1000;
const WRITE_AFTER = 1000;

const KEY = "queries";

function database(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("akidev", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("saved");
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function inStore<T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await database();
  return new Promise((resolve, reject) => {
    const request = action(db.transaction("saved", mode).objectStore("saved"));
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

// The cache changes many times while a page loads, so it is written once the changes stop.
let latest: PersistedClient | undefined;
let timer: ReturnType<typeof setTimeout> | undefined;
const persistor = {
  persistClient(client: PersistedClient) {
    latest = client;
    timer ??= setTimeout(() => {
      timer = undefined;
      void inStore("readwrite", (store) => store.put(latest, KEY)).catch(() => {});
    }, WRITE_AFTER);
  },
  restoreClient: () => inStore<PersistedClient | undefined>("readonly", (store) => store.get(KEY)),
  removeClient: () => inStore("readwrite", (store) => store.delete(KEY)).then(() => {}),
};

/** How long a saved page may be used. The query client must keep these queries at least this long, or they are dropped soon after they are restored. */
export const SAVED_FOR = DAY;

/**
 * Fills the query client from the last visit, then keeps the copy up to date. Called after the page
 * has loaded, never while it renders, so the first draw is the one the server made. A copy from
 * another build is thrown away, in case the shape of the data changed.
 */
export function saveQueries(client: QueryClient) {
  if (!("indexedDB" in window)) return;
  const buster = process.env.NEXT_PUBLIC_BUILD_ID;
  const dehydrateOptions: DehydrateOptions = {
    shouldDehydrateQuery: (query) => query.state.status === "success" && SAVED.includes(String(query.queryKey[0])),
  };
  void persistQueryClient({ queryClient: client, persistor, maxAge: SAVED_FOR, buster, dehydrateOptions })
    // It saves only when the cache changes after this point. A page that came from the server with its
    // data and never asks again would be saved never, so save what is there once.
    .then(() => persistor.persistClient({ buster: buster ?? "", timestamp: Date.now(), clientState: dehydrate(client, dehydrateOptions) }))
    .catch(() => {});
}
