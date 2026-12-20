import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Where the APIs run locally: `make api` serves every service on :7080.
const api = process.env.API_PROXY ?? "http://localhost:7080";

const repo = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));

// In development the APIs are proxied same-origin, so VITE_API_URL stays unset
// and the session cookie (host-only on localhost) reaches both identity and
// tasks. Production builds set VITE_API_URL (and friends); see README.md.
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
    port: 5174,
    strictPort: true,
    proxy: {
      // Only the API: /tasks/:id is also a page of this app.
      "/tasks/v1": api,
      "/identity": api,
      "/.well-known": api,
    },
  },
  preview: {
    port: 5174,
    strictPort: true,
  },
  build: {
    target: "es2023",
    sourcemap: true,
  },
});
