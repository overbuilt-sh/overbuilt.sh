/*
 * Where an app's APIs and the accounts app live, read from Vite env at build
 * time:
 *
 * - VITE_API_URL: the origin serving every /<service>/v1 API, such as
 *   https://api.overbuilt.sh. Unset means same origin, which is what local
 *   development uses (the Vite dev server proxies /identity, /tasks, ...).
 * - VITE_ACCOUNTS_URL: the accounts app, where sign-in redirects go.
 *
 * configureRuntime() overrides either, for tests or unusual deployments; call
 * it before creating clients.
 */

export interface RuntimeConfig {
  /** Prefix for every API path; "" means same origin. Never ends with a slash. */
  apiUrl: string;
  /** Origin of the accounts app, e.g. https://accounts.overbuilt.sh. */
  accountsUrl: string;
}

const env: Record<string, string | boolean | undefined> = import.meta.env ?? {};

function trimSlash(url: string): string {
  return url.replace(/\/+$/, "");
}

function envString(name: string): string | undefined {
  const value = env[name];
  return typeof value === "string" && value.trim() !== "" ? value.trim() : undefined;
}

const config: RuntimeConfig = {
  apiUrl: trimSlash(envString("VITE_API_URL") ?? ""),
  accountsUrl: trimSlash(envString("VITE_ACCOUNTS_URL") ?? (env.DEV ? "http://localhost:5173" : "https://accounts.overbuilt.sh")),
};

export function runtimeConfig(): Readonly<RuntimeConfig> {
  return config;
}

export function configureRuntime(overrides: Partial<RuntimeConfig>) {
  if (overrides.apiUrl !== undefined) config.apiUrl = trimSlash(overrides.apiUrl);
  if (overrides.accountsUrl !== undefined) config.accountsUrl = trimSlash(overrides.accountsUrl);
}

/** Reads a VITE_* variable with a fallback, e.g. appUrl("VITE_TASKS_URL", "http://localhost:5174"). */
export function envUrl(name: string, fallback: string): string {
  return trimSlash(envString(name) ?? fallback);
}
