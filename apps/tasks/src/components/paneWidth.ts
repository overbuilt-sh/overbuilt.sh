/** The task pane's width, as the user last dragged it; null means the default. */

const KEY = "overbuilt-tasks-pane-width";
export const PANE_MIN = 352;
/** At least this much of the list stays visible beside the pane. */
export const LIST_MIN = 360;

export function loadPaneWidth(): number | null {
  try {
    const value = Number(localStorage.getItem(KEY));
    return Number.isFinite(value) && value >= PANE_MIN ? value : null;
  } catch {
    return null;
  }
}

export function savePaneWidth(width: number | null) {
  try {
    if (width === null) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, String(Math.round(width)));
  } catch {
    // Storage is off: the width lasts until the page reloads.
  }
}
