import { bindings, defineConfig, triggers } from "cf/config";
import * as entrypoint from "./src/index.ts" with { type: "cf-worker" };

export default defineConfig({
	worker: {
		name: "sources-analytics",
		compatibilityDate: "2026-10-06",
		entrypoint,
		env: {
			// Set the value as a secret, never in this file: see .dev.vars.example.
			POSTHOG_TOKEN: bindings.secret(),
		},
		triggers: [triggers.fetch({ pattern: "sources.akidev.live/read/*", zone: "akidev.live" })],
	},
});
