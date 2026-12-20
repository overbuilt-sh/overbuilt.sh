import { runtimeConfig } from "./config";

/*
 * After signing in, the accounts app sends people back where they came from
 * (`?return_to=`). Only our own apps are allowed as targets, so a crafted link
 * can't bounce a fresh session to someone else's site: paths on this origin,
 * any http(s) localhost port in development, and https overbuilt.sh or its
 * subdomains.
 */

const LOCAL_HOSTS = new Set(["localhost", "127.0.0.1", "[::1]"]);

export function isAllowedReturnTo(target: string, base: string = window.location.origin): boolean {
  if (!target) return false;
  // Relative paths stay on this origin; "//host" and "/\host" are protocol-relative tricks.
  if (target.startsWith("/")) return !target.startsWith("//") && !target.startsWith("/\\");
  let url: URL;
  try {
    url = new URL(target, base);
  } catch {
    return false;
  }
  if (url.username || url.password) return false;
  if (url.protocol !== "https:" && url.protocol !== "http:") return false;
  if (LOCAL_HOSTS.has(url.hostname)) return true;
  if (url.protocol !== "https:") return false;
  return url.hostname === "overbuilt.sh" || url.hostname.endsWith(".overbuilt.sh");
}

/** The `return_to` value if it's allowed, else the fallback. */
export function safeReturnTo(target: string | null | undefined, fallback = "/"): string {
  return target && isAllowedReturnTo(target) ? target : fallback;
}

/** The accounts app's sign-in page, returning to `returnTo` (default: the current page) afterwards. */
export function signInUrl(returnTo: string = window.location.href): string {
  const { accountsUrl } = runtimeConfig();
  const sameOrigin = new URL(accountsUrl, window.location.href).origin === window.location.origin;
  if (sameOrigin) {
    // Inside the accounts app itself, keep return_to a path: shorter, and it can't leave.
    const url = new URL(returnTo, window.location.href);
    const path = url.origin === window.location.origin ? url.pathname + url.search + url.hash : returnTo;
    return path === "/" ? "/sign-in" : `/sign-in?return_to=${encodeURIComponent(path)}`;
  }
  return `${accountsUrl}/sign-in?return_to=${encodeURIComponent(returnTo)}`;
}
