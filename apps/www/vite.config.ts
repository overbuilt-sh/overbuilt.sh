import react from "@vitejs/plugin-react";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Where the APIs run locally: `make api` serves every service on :7080.
const api = process.env.API_PROXY ?? "http://localhost:7080";

const repo = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));

// Static pages, one HTML file each. The early-access form calls identity:
// proxied same-origin in development, on VITE_API_URL in production.
// Fonts come from cdn.overbuilt.sh.
export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      // Generated from contracts/ by `make contracts`; never committed.
      "@contracts": repo("gen/ts"),
    },
  },
  server: { port: 5175, strictPort: true, proxy: { "/identity": api } },
  preview: { port: 5175, strictPort: true },
  build: {
    target: "es2023",
    sourcemap: true,
    rolldownOptions: {
      input: { home: resolve(import.meta.dirname, "index.html"), type: resolve(import.meta.dirname, "type/index.html") },
    },
  },
});
