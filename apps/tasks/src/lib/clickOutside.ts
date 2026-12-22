import { useEffect, useRef, type RefObject } from "react";

/** Open layers that take the next outside click to dismiss themselves. */
const LAYERS = ".ob-menu:not([hidden]), .ob-popover:not([hidden]), dialog[open]";
/** Clicks that do something of their own: links, task rows (they switch the pane to that task) and toasts. */
const OWN_ACTION = "a[href], .tk-row, .ob-toaster";

/**
 * Closes a panel on a click outside it. The click still does what it normally
 * does. While something inside is marked `data-unsaved`, the panel stays and
 * that field gets the focus back, so a stray click can't lose what was typed.
 */
export function useClickOutside(panel: RefObject<HTMLElement | null>, active: boolean, close: () => void) {
  const latest = useRef(close);
  useEffect(() => {
    latest.current = close;
  });
  useEffect(() => {
    if (!active) return;
    // Decided on press, before the press dismisses a menu or blurs a field:
    // it must also start outside, so selecting text or resizing doesn't count.
    let outside = false;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Element;
      outside = event.button === 0 && !panel.current?.contains(target) && !target.closest(OWN_ACTION) && !document.querySelector(LAYERS);
    };
    const onClick = (event: MouseEvent) => {
      if (!outside || !panel.current || panel.current.contains(event.target as Node)) return;
      outside = false;
      const unsaved = panel.current.querySelector("[data-unsaved]");
      if (unsaved) unsaved.querySelector<HTMLElement>("textarea, input")?.focus();
      else latest.current();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("click", onClick);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("click", onClick);
    };
  }, [active, panel]);
}
