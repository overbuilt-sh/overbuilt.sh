import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cx } from "../cx";
import { XIcon } from "../icons";
import { Button, type ButtonVariant } from "./button";

/*
 * A modal on the native <dialog> element: the browser gives us the focus trap,
 * Escape to close, the top layer and an inert background for free. It renders at
 * the end of the body, so styles meant for whatever opened it don't reach it.
 * React bubbles cancel and close, so each ignores those of dialogs opened from it.
 */

export interface DialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  size?: "sm" | "md" | "lg";
  /** Prevent closing with Escape or a backdrop click, e.g. while a request runs or a secret is on screen. */
  dismissible?: boolean;
  className?: string;
}

export function Dialog({ open, onOpenChange, title, description, children, footer, size = "md", dismissible = true, className }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const descriptionId = useId();

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  if (typeof document === "undefined") return null;
  return createPortal(
    <dialog
      ref={ref}
      className={cx("ob-dialog", className)}
      data-size={size}
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      onCancel={(e) => {
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        if (dismissible) onOpenChange(false);
      }}
      onClose={(e) => {
        if (open && e.target === e.currentTarget) onOpenChange(false);
      }}
      onMouseDown={(e) => {
        // A press that starts on the backdrop (the dialog element itself, outside its box) closes it.
        if (!dismissible || e.target !== e.currentTarget) return;
        const rect = e.currentTarget.getBoundingClientRect();
        const inside = e.clientX >= rect.left && e.clientX <= rect.right && e.clientY >= rect.top && e.clientY <= rect.bottom;
        if (!inside) onOpenChange(false);
      }}
    >
      {open ? (
        <>
          <div className="ob-dialog-header">
            <h2 id={titleId} className="ob-dialog-title">
              {title}
            </h2>
            {description ? (
              <p id={descriptionId} className="ob-dialog-description">
                {description}
              </p>
            ) : null}
          </div>
          {children ? <div className="ob-dialog-body">{children}</div> : <div style={{ height: "var(--space-5)" }} />}
          {footer ? <div className="ob-dialog-footer">{footer}</div> : null}
          {dismissible ? (
            <Button variant="ghost" size="icon-sm" className="ob-dialog-close" aria-label="Close" onClick={() => onOpenChange(false)}>
              <XIcon />
            </Button>
          ) : null}
        </>
      ) : null}
    </dialog>,
    document.body,
  );
}

export interface ConfirmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description?: ReactNode;
  confirmLabel?: string;
  cancelLabel?: string;
  variant?: ButtonVariant;
  /** May return a promise; the dialog shows a spinner and stays open until it settles, and closes only on success. */
  onConfirm: () => unknown;
  children?: ReactNode;
}

export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  description,
  confirmLabel = "Confirm",
  cancelLabel = "Cancel",
  variant = "destructive",
  onConfirm,
  children,
}: ConfirmDialogProps) {
  const [pending, setPending] = useState(false);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !pending && onOpenChange(next)}
      title={title}
      description={description}
      size="sm"
      dismissible={!pending}
      footer={
        <>
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={pending}>
            {cancelLabel}
          </Button>
          <Button
            variant={variant}
            loading={pending}
            autoFocus
            onClick={async () => {
              setPending(true);
              try {
                await onConfirm();
                onOpenChange(false);
              } catch {
                // The caller reports the error (usually with a toast); keep the dialog open to retry.
              } finally {
                setPending(false);
              }
            }}
          >
            {confirmLabel}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  );
}

export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The panel's accessible name. */
  label: string;
  children?: ReactNode;
  className?: string;
}

/**
 * A panel that slides in from the right edge, for looking at one item without
 * leaving a list. Full screen on small viewports. Like Dialog, it's a native
 * modal <dialog>: focus is trapped, Escape and a backdrop click close it.
 */
export function Sheet({ open, onOpenChange, label, children, className }: SheetProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  if (typeof document === "undefined") return null;
  return createPortal(
    <dialog
      ref={ref}
      className={cx("ob-sheet", className)}
      aria-label={label}
      onCancel={(e) => {
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        onOpenChange(false);
      }}
      onClose={(e) => {
        if (open && e.target === e.currentTarget) onOpenChange(false);
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onOpenChange(false);
      }}
    >
      {open ? <div className="ob-sheet-panel">{children}</div> : null}
    </dialog>,
    document.body,
  );
}
