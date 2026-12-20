import { useSyncExternalStore, type ReactNode } from "react";
import { AlertCircleIcon, CheckCircleIcon, InfoIcon, XIcon } from "../icons";

/*
 * Toasts live in a module-level store, so anything (a mutation callback, a
 * fetch wrapper) can call toast() without a context. Render <Toaster /> once.
 */

export type ToastVariant = "default" | "success" | "destructive";

export interface ToastOptions {
  title: ReactNode;
  description?: ReactNode;
  variant?: ToastVariant;
  /** Milliseconds before it hides; 0 keeps it until dismissed. */
  duration?: number;
  /** A button in the toast, such as Undo; pressing it runs onClick and dismisses the toast. */
  action?: { label: string; onClick: () => void };
}

interface ToastItem extends ToastOptions {
  id: number;
}

let toasts: ToastItem[] = [];
let nextId = 1;
const listeners = new Set<() => void>();
const timers = new Map<number, ReturnType<typeof setTimeout>>();

function emit() {
  for (const l of listeners) l();
}

export function dismissToast(id: number) {
  toasts = toasts.filter((t) => t.id !== id);
  const timer = timers.get(id);
  if (timer) clearTimeout(timer);
  timers.delete(id);
  emit();
}

export function toast(options: ToastOptions | string): number {
  const item: ToastItem = { id: nextId++, ...(typeof options === "string" ? { title: options } : options) };
  toasts = [...toasts, item].slice(-4);
  const duration = item.duration ?? (item.variant === "destructive" ? 7000 : 4000);
  if (duration > 0) timers.set(item.id, setTimeout(() => dismissToast(item.id), duration));
  emit();
  return item.id;
}

toast.success = (title: ReactNode, description?: ReactNode) => toast({ title, description, variant: "success" });
toast.error = (title: ReactNode, description?: ReactNode) => toast({ title, description, variant: "destructive" });

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

const icons: Record<ToastVariant, ReactNode> = {
  default: <InfoIcon />,
  success: <CheckCircleIcon />,
  destructive: <AlertCircleIcon />,
};

export function Toaster() {
  const items = useSyncExternalStore(
    subscribe,
    () => toasts,
    () => toasts,
  );
  return (
    <section className="ob-toaster" aria-label="Notifications">
      <ol style={{ display: "contents", listStyle: "none", padding: 0 }}>
        {items.map((t) => (
          <li
            key={t.id}
            className="ob-toast"
            data-variant={t.variant ?? "default"}
            role={t.variant === "destructive" ? "alert" : "status"}
            aria-live={t.variant === "destructive" ? "assertive" : "polite"}
          >
            {icons[t.variant ?? "default"]}
            <div style={{ minWidth: 0 }}>
              <div className="ob-toast-title">{t.title}</div>
              {t.description ? <div className="ob-toast-description">{t.description}</div> : null}
            </div>
            {t.action ? (
              <button
                type="button"
                className="ob-button ob-toast-action"
                data-variant="outline"
                data-size="sm"
                onClick={() => {
                  t.action?.onClick();
                  dismissToast(t.id);
                }}
              >
                {t.action.label}
              </button>
            ) : null}
            <button
              type="button"
              className="ob-button"
              data-variant="ghost"
              data-size="icon-sm"
              style={{ height: "1.5rem", width: "1.5rem", marginTop: "-0.125rem" }}
              aria-label="Dismiss notification"
              onClick={() => dismissToast(t.id)}
            >
              <XIcon />
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
