"use client";

import { useState } from "react";

export function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    navigator.clipboard.writeText(text).then(() => setCopied(true), () => {});
  };
  return (
    <button type="button" onClick={copy} className="mt-3 inline-flex h-11 items-center rounded-md border border-line px-5 text-[15px] font-semibold text-ink">
      {copied ? "Copied" : "Copy link"}
    </button>
  );
}
