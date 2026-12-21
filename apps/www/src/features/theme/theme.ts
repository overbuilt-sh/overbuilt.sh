export type Theme = "system" | "light" | "dark";

const KEY = "overbuilt-theme";
/** Fired on `document` when the theme changes, so canvases can repaint. */
export const THEME_EVENT = "overbuilt-theme";

export function readTheme(): Theme {
  try {
    const value = localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  if (theme === "system") root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", theme);
  try {
    if (theme === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, theme);
  } catch {
    // Private mode: the choice lasts until the tab closes.
  }
  document.dispatchEvent(new Event(THEME_EVENT));
}
