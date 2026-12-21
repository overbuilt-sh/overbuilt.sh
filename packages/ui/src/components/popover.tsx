import { cloneElement, useCallback, useEffect, useId, useRef, useState, type MouseEvent, type ReactElement, type ReactNode, type Ref } from "react";
import { cx } from "../cx";

/*
 * A non-modal popover (WAI-ARIA disclosure): the trigger toggles a panel of
 * controls, such as a list's view options. Unlike a menu, the panel holds
 * ordinary controls and Tab moves through them. Escape, a click outside, or
 * the trigger again closes it, and focus returns to the trigger.
 */

type TriggerProps = {
  id?: string;
  onClick?: (e: MouseEvent<HTMLElement>) => void;
  "aria-expanded"?: boolean;
  "aria-controls"?: string;
  ref?: Ref<HTMLElement>;
};

export interface PopoverProps {
  trigger: ReactElement<TriggerProps>;
  children: ReactNode;
  /** Names the panel for assistive tech. */
  label: string;
  align?: "start" | "end";
  className?: string;
}

export function Popover({ trigger, children, label, align = "start", className }: PopoverProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLElement | null>(null);
  const panelId = useId();

  const close = useCallback((restoreFocus = true) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!open) return;
    panelRef.current?.querySelector<HTMLElement>("button, input, [tabindex]:not([tabindex='-1'])")?.focus();
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) close(false);
    };
    const onFocusIn = (e: FocusEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) close(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("focusin", onFocusIn);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("focusin", onFocusIn);
    };
  }, [open, close]);

  const triggerElement = cloneElement(trigger, {
    ref: (el: HTMLElement | null) => {
      triggerRef.current = el;
    },
    "aria-expanded": open,
    "aria-controls": open ? panelId : undefined,
    onClick: (e: MouseEvent<HTMLElement>) => {
      trigger.props.onClick?.(e);
      setOpen((v) => !v);
    },
  });

  return (
    <div
      className={cx("ob-popover-root", className)}
      ref={rootRef}
      onKeyDown={(e) => {
        if (e.key === "Escape" && open) {
          e.preventDefault();
          e.stopPropagation();
          close();
        }
      }}
    >
      {triggerElement}
      {open ? (
        <div ref={panelRef} id={panelId} role="dialog" aria-label={label} className="ob-popover" data-align={align}>
          {children}
        </div>
      ) : null}
    </div>
  );
}

/** A row in a popover: a label on the left and its control on the right, or under it when `stacked`. */
export function PopoverRow({ label, children, stacked }: { label: ReactNode; children: ReactNode; stacked?: boolean }) {
  return (
    <div className="ob-popover-row" data-stacked={stacked || undefined}>
      <span className="ob-popover-row-label">{label}</span>
      {children}
    </div>
  );
}

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

/** A choice of a few options shown side by side (a radio group). */
export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  label: string;
}) {
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const index = options.findIndex((o) => o.value === value);
  const move = (to: number) => {
    const next = options[(to + options.length) % options.length];
    if (!next) return;
    onChange(next.value);
    refs.current[(to + options.length) % options.length]?.focus();
  };
  return (
    <div role="radiogroup" aria-label={label} className="ob-segmented">
      {options.map((o, i) => (
        <button
          key={o.value}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          tabIndex={o.value === value || (index === -1 && i === 0) ? 0 : -1}
          className="ob-segmented-option"
          onClick={() => onChange(o.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowRight" || e.key === "ArrowDown") {
              e.preventDefault();
              move(i + 1);
            } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
              e.preventDefault();
              move(i - 1);
            }
          }}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
