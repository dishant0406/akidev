import { bindings, defineConfig, triggers } from "cf/config";
import * as entrypoint from "./src/index.ts" with { type: "cf-worker" };

export default defineConfig({
	worker: {
		name: "sources-analytics",
		compatibilityDate: "2026-10-06",
		entrypoint,
		env: {
			// The project token is public by design: it only lets events in (the website ships the same one).
			POSTHOG_TOKEN: bindings.text("phc_uzwSUL8GZ3xDXZHsEFCqD7Uiv4zn4QYBepcCRo5PVfto"),
		},
		triggers: [triggers.fetch({ pattern: "sources.akidev.live/read/*", zone: "akidev.live" })],
	},
});
