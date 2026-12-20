/*
 * Where an app's APIs and the SSO app live, read from Vite env at build
 * time:
 *
 * - VITE_API_URL: the origin serving every /<service>/v1 API, such as
 *   https://api.overbuilt.sh. Unset means same origin, which is what local
 *   development uses (the Vite dev server proxies /identity, /tasks, ...).
 * - VITE_SSO_URL: the SSO app, where sign-in redirects go.
 *
 * configureRuntime() overrides either, for tests or unusual deployments; call
 * it before creating clients.
 */

export interface RuntimeConfig {
  /** Prefix for every API path; "" means same origin. Never ends with a slash. */
  apiUrl: string;
  /** Origin of the SSO app, e.g. https://sso.overbuilt.sh. */
  ssoUrl: string;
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
  ssoUrl: trimSlash(envString("VITE_SSO_URL") ?? (env.DEV ? "http://localhost:5173" : "https://sso.overbuilt.sh")),
};

export function runtimeConfig(): Readonly<RuntimeConfig> {
  return config;
}

export function configureRuntime(overrides: Partial<RuntimeConfig>) {
  if (overrides.apiUrl !== undefined) config.apiUrl = trimSlash(overrides.apiUrl);
  if (overrides.ssoUrl !== undefined) config.ssoUrl = trimSlash(overrides.ssoUrl);
}

/** Reads a VITE_* variable with a fallback, e.g. appUrl("VITE_TASKS_URL", "http://localhost:5174"). */
export function envUrl(name: string, fallback: string): string {
  return trimSlash(envString(name) ?? fallback);
}
