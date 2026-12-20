"use client";

import { QueryClient, QueryClientProvider } from "react-query";
import { useEffect, useState, type ReactNode } from "react";

import { SAVED, SAVED_FOR, saveQueries } from "@/lib/saved-queries";

export default function QueryProvider({ children }: { children: ReactNode }) {
  const [client] = useState(() => {
    const client = new QueryClient({
      defaultOptions: { queries: { refetchOnWindowFocus: false, staleTime: 5 * 60 * 1000, retry: 1 } },
    });
    // Only these are kept long: the rest (a play, with its expiring link) is dropped soon after it is used.
    for (const key of SAVED) client.setQueryDefaults(key, { cacheTime: SAVED_FOR });
    return client;
  });
  useEffect(() => saveQueries(client), [client]);

  return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
}
