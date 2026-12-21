import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { cx } from "../cx";

/*
 * A handle on a panel's edge that resizes it: drag it, or focus it and use the
 * arrow keys (Shift for bigger steps), Home and End. Double-click or Enter puts
 * the panel back to its default size. It's a window splitter (APG): a
 * focusable separator whose value is the panel's size in pixels.
 */

const STEP = 16;
const BIG_STEP = 64;

export function clampSize(size: number, min: number, max: number): number {
  return Math.round(Math.min(Math.max(size, min), Math.max(min, max)));
}

/**
 * The size a key moves to, or null for keys the handle doesn't use. `edge` is
 * where the handle sits on the panel: on its start (left) edge, moving left
 * grows the panel.
 */
export function sizeForKey(key: string, shift: boolean, size: number, min: number, max: number, edge: "start" | "end"): number | null {
  const step = shift ? BIG_STEP : STEP;
  const grow = edge === "start" ? "ArrowLeft" : "ArrowRight";
  const shrink = edge === "start" ? "ArrowRight" : "ArrowLeft";
  if (key === grow) return clampSize(size + step, min, max);
  if (key === shrink) return clampSize(size - step, min, max);
  if (key === "Home") return clampSize(min, min, max);
  if (key === "End") return clampSize(max, min, max);
  return null;
}

export function ResizeHandle({
  size,
  min,
  max,
  onResize,
  onReset,
  edge = "start",
  label,
  controls,
  className,
}: {
  /** The panel's current width in pixels. Read when a drag or key starts, so it can come from layout. */
  size: () => number;
  min: number;
  max: () => number;
  onResize: (size: number) => void;
  /** Back to the default size: double-click or Enter. */
  onReset?: () => void;
  /** Which edge of the panel the handle is on. */
  edge?: "start" | "end";
  label: string;
  /** The id of the panel it resizes. */
  controls?: string;
  className?: string;
}) {
  const drag = useRef<{ x: number; size: number; max: number } | null>(null);

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    event.currentTarget.focus();
    drag.current = { x: event.clientX, size: size(), max: max() };
    document.documentElement.dataset.obResizing = "";
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const start = drag.current;
    if (!start) return;
    const moved = event.clientX - start.x;
    onResize(clampSize(start.size + (edge === "start" ? -moved : moved), min, start.max));
  };

  const end = (event: PointerEvent<HTMLDivElement>) => {
    if (!drag.current) return;
    drag.current = null;
    delete document.documentElement.dataset.obResizing;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Enter" && onReset) {
      event.preventDefault();
      onReset();
      return;
    }
    const next = sizeForKey(event.key, event.shiftKey, size(), min, max(), edge);
    if (next === null) return;
    event.preventDefault();
    onResize(next);
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-controls={controls}
      aria-valuemin={min}
      aria-valuemax={Math.round(max())}
      aria-valuenow={Math.round(size())}
      tabIndex={0}
      className={cx("ob-resize-handle", className)}
      data-edge={edge}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      onLostPointerCapture={end}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
