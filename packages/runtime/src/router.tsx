import { useEffect, useMemo, useSyncExternalStore, type AnchorHTMLAttributes, type MouseEvent, type Ref } from "react";

/*
 * A small router on the History API. Patterns are paths with `:param`
 * segments and an optional trailing `*` that captures the rest:
 *
 *   /tokens            /tokens/:id            /docs/*
 *
 * The location is a module-level store, so navigate() works anywhere, and
 * components subscribe with useLocation().
 */

export type Params = Record<string, string>;

export interface RouterLocation {
  pathname: string;
  search: string;
  hash: string;
}

/** Matches a pattern against a pathname; returns the params, or null. Trailing slashes are ignored. */
export function matchPath(pattern: string, pathname: string): Params | null {
  const pat = split(pattern);
  const path = split(pathname);
  const params: Params = {};
  for (let i = 0; i < pat.length; i++) {
    const seg = pat[i]!;
    if (seg === "*") {
      params["*"] = path.slice(i).map(decode).join("/");
      return params;
    }
    const part = path[i];
    if (part === undefined) return null;
    if (seg.startsWith(":")) {
      params[seg.slice(1)] = decode(part);
    } else if (seg !== part) {
      return null;
    }
  }
  return path.length === pat.length ? params : null;
}

function split(path: string): string[] {
  return path.split("/").filter(Boolean);
}

function decode(segment: string): string {
  try {
    return decodeURIComponent(segment);
  } catch {
    return segment;
  }
}

/** How specific a pattern is, so /tokens/new beats /tokens/:id and both beat /*. */
export function patternScore(pattern: string): number {
  const segments = split(pattern);
  const wildcard = segments[segments.length - 1] === "*";
  return segments.reduce((score, seg) => score + (seg === "*" ? 0 : seg.startsWith(":") ? 3 : 4), 0) * 10 + (wildcard ? 0 : 1);
}

/** Finds the most specific route matching a pathname. */
export function findRoute<R extends { path: string }>(routes: readonly R[], pathname: string): { route: R; params: Params } | null {
  let best: { route: R; params: Params; score: number } | null = null;
  for (const route of routes) {
    const params = matchPath(route.path, pathname);
    if (!params) continue;
    const score = patternScore(route.path);
    if (!best || score > best.score) best = { route, params, score };
  }
  return best ? { route: best.route, params: best.params } : null;
}

/** Fills a pattern's params: buildPath("/tokens/:id", { id: "t_1" }) === "/tokens/t_1". */
export function buildPath(pattern: string, params: Params = {}, query?: Record<string, string | undefined>): string {
  const path = pattern.replace(/:([A-Za-z0-9_]+)/g, (_, name: string) => encodeURIComponent(params[name] ?? ""));
  const qs = query ? new URLSearchParams(Object.entries(query).filter((e): e is [string, string] => e[1] !== undefined)).toString() : "";
  return qs ? `${path}?${qs}` : path;
}

/* ---------- The location store ---------- */

const listeners = new Set<() => void>();
let snapshot: RouterLocation | null = null;

function readLocation(): RouterLocation {
  const { pathname, search, hash } = window.location;
  if (!snapshot || snapshot.pathname !== pathname || snapshot.search !== search || snapshot.hash !== hash) {
    snapshot = { pathname, search, hash };
  }
  return snapshot;
}

function emit() {
  for (const l of listeners) l();
}

function subscribe(listener: () => void) {
  if (listeners.size === 0) window.addEventListener("popstate", emit);
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.removeEventListener("popstate", emit);
  };
}

export interface NavigateOptions {
  replace?: boolean;
  /** Keep the scroll position (default: scroll to top on a new page). */
  preserveScroll?: boolean;
}

function isExternal(to: string): boolean {
  if (!/^[a-z][a-z0-9+.-]*:/i.test(to) && !to.startsWith("//")) return false;
  try {
    return new URL(to, window.location.href).origin !== window.location.origin;
  } catch {
    return true;
  }
}

/** Goes to a path in this app, or loads the page for a URL on another origin. */
export function navigate(to: string, options: NavigateOptions = {}) {
  if (isExternal(to)) {
    if (options.replace) window.location.replace(to);
    else window.location.assign(to);
    return;
  }
  const url = new URL(to, window.location.href);
  const target = url.pathname + url.search + url.hash;
  const current = window.location.pathname + window.location.search + window.location.hash;
  if (target === current) return;
  const samePage = url.pathname === window.location.pathname;
  if (options.replace) window.history.replaceState(null, "", target);
  else window.history.pushState(null, "", target);
  if (!options.preserveScroll && !samePage && !url.hash) window.scrollTo(0, 0);
  emit();
}

export function useLocation(): RouterLocation {
  return useSyncExternalStore(subscribe, readLocation, () => ({ pathname: "/", search: "", hash: "" }));
}

export function useNavigate(): typeof navigate {
  return navigate;
}

/** The query string as URLSearchParams, memoized per location. */
export function useSearchParams(): URLSearchParams {
  const { search } = useLocation();
  return useMemo(() => new URLSearchParams(search), [search]);
}

/** Sets query params on the current URL without a new history entry by default. */
export function setSearchParams(update: Record<string, string | null | undefined>, options: NavigateOptions = { replace: true }) {
  const params = new URLSearchParams(window.location.search);
  for (const [key, value] of Object.entries(update)) {
    if (value === null || value === undefined || value === "") params.delete(key);
    else params.set(key, value);
  }
  const qs = params.toString();
  navigate(`${window.location.pathname}${qs ? `?${qs}` : ""}${window.location.hash}`, { ...options, preserveScroll: true });
}

/** Whether a link to `to` is the current page; prefix match unless `exact`. */
export function useIsActive(to: string, exact = false): boolean {
  const { pathname } = useLocation();
  const target = to.split(/[?#]/)[0] || "/";
  if (exact || target === "/") return pathname === target || pathname === `${target}/`;
  return pathname === target || pathname.startsWith(`${target.replace(/\/$/, "")}/`);
}

/* ---------- Components ---------- */

export interface LinkProps extends Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "href"> {
  to: string;
  replace?: boolean;
  /** Mark the link aria-current="page" only on an exact match. */
  exact?: boolean;
  ref?: Ref<HTMLAnchorElement>;
}

/** An <a> that navigates client-side; modified clicks and other origins behave like normal links. */
export function Link({ to, replace, exact, onClick, target, ...rest }: LinkProps) {
  const active = useIsActive(to, exact);
  const handle = (e: MouseEvent<HTMLAnchorElement>) => {
    onClick?.(e);
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if ((target && target !== "_self") || isExternal(to)) return;
    e.preventDefault();
    navigate(to, replace ? { replace } : {});
  };
  return <a href={to} target={target} aria-current={active ? "page" : undefined} onClick={handle} {...rest} />;
}

/** Navigates once rendered (replacing the current entry by default). */
export function Redirect({ to, replace = true }: { to: string; replace?: boolean }) {
  useEffect(() => {
    navigate(to, { replace });
  }, [to, replace]);
  return null;
}
