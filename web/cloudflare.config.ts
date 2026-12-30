import { defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "imgpipe",
    compatibilityDate: "2026-12-13",
    workersDev: true,
    previewUrls: true,
    observability: { enabled: true },
    domains: ["imgpipe.skm.tools"],
  },
});
