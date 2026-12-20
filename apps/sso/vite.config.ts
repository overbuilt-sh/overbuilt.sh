import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Where the APIs run locally: `make api` serves every service on :7080. Set
// API_PROXY=http://localhost:7100 to use identity alone (`make dev SERVICE=identity`).
const api = process.env.API_PROXY ?? "http://localhost:7080";

const repo = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));

// In development the APIs are proxied same-origin, so VITE_API_URL stays unset
// and cookies just work. Production builds set VITE_API_URL (and friends) to
// the real origins; see README.md.
export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      // Generated from contracts/ by `make contracts`; never committed.
      "@contracts": repo("gen/ts"),
      "@openapi": repo("gen/openapi"),
    },
  },
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      "/identity": api,
      "/tasks/v1": api,
      "/.well-known": api,
    },
  },
  preview: {
    port: 5173,
    strictPort: true,
  },
  build: {
    target: "es2023",
    sourcemap: true,
  },
});
