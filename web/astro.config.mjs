import node from "@astrojs/node";
import { defineConfig, fontProviders } from "astro/config";

const fallbacks = ["system-ui", "sans-serif"];

export default defineConfig({
  server: { host: "127.0.0.1", port: 8082 },
  output: "server",
  adapter: node({ mode: "standalone" }),
  // In dev, the browser reaches the API through the page's own origin. `xfwd`
  // appends the visitor's address to X-Forwarded-For, as a deployed proxy must.
  vite: {
    server: {
      proxy: {
        "/api/": {
          target: process.env.API_URL ?? "http://127.0.0.1:8083",
          xfwd: true,
        },
      },
    },
  },
  // Only the weights the page uses. Files are self-hosted at build time.
  fonts: [
    {
      provider: fontProviders.fontsource(),
      name: "Plus Jakarta Sans",
      cssVariable: "--font-display",
      weights: [700, 800],
      styles: ["normal"],
      fallbacks,
    },
    {
      provider: fontProviders.fontsource(),
      name: "Inter",
      cssVariable: "--font-sans",
      weights: [500],
      styles: ["normal"],
      fallbacks,
    },
  ],
});
