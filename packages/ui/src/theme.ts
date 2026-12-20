import { useCallback, useSyncExternalStore } from "react";

/*
 * The theme preference: "system" follows prefers-color-scheme, "light" and
 * "dark" pin it with <html data-theme>. Stored in localStorage so it survives
 * reloads; call applyStoredTheme() before React renders to avoid a flash.
 */

export type ThemePreference = "system" | "light" | "dark";

const STORAGE_KEY = "ob-theme";
const listeners = new Set<() => void>();

function read(): ThemePreference {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

function apply(theme: ThemePreference) {
  const root = document.documentElement;
  if (theme === "system") root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", theme);
}

export function applyStoredTheme() {
  if (typeof document !== "undefined") apply(read());
}

export function setTheme(theme: ThemePreference) {
  try {
    if (theme === "system") localStorage.removeItem(STORAGE_KEY);
    else localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // Storage unavailable (private mode): the choice lasts for this page only.
  }
  apply(theme);
  for (const l of listeners) l();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  const onStorage = (e: StorageEvent) => {
    if (e.key === STORAGE_KEY) {
      apply(read());
      listener();
    }
  };
  window.addEventListener("storage", onStorage);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("storage", onStorage);
  };
}

export function useTheme(): [ThemePreference, (theme: ThemePreference) => void] {
  const theme = useSyncExternalStore(subscribe, read, () => "system" as const);
  return [theme, useCallback(setTheme, [])];
}
