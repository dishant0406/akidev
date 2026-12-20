"use client";

import { Toaster as Sonner } from "sonner";

// A toast is the app's own: a raised pill at the bottom, centred. On a phone it sits above the tab bar, and
// an action in it (the update's Reload) looks like the site's main button.
export function Toaster() {
  return (
    <Sonner
      theme="dark"
      position="bottom-center"
      mobileOffset={{ bottom: "calc(4.5rem + env(safe-area-inset-bottom))" }}
      toastOptions={{
        unstyled: true,
        classNames: {
          toast:
            "flex max-w-[560px] items-center gap-2 material-panel rounded-xl px-4 py-2.5 text-sm text-ink shadow-[0_0_0_1px_rgb(var(--ink)/0.08),0_24px_60px_rgb(0_0_0/0.55)]",
          actionButton:
            "ml-auto shrink-0 cursor-pointer rounded-md bg-ink px-3 py-1.5 text-[13px] font-semibold text-canvas transition-transform duration-150 ease-spring active:scale-[0.97]",
        },
      }}
    />
  );
}
