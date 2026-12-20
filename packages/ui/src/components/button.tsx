import type { ButtonHTMLAttributes, ReactNode, Ref } from "react";
import { cx } from "../cx";
import { Spinner } from "./feedback";

export type ButtonVariant = "default" | "secondary" | "outline" | "ghost" | "destructive" | "link";
export type ButtonSize = "sm" | "md" | "lg" | "icon" | "icon-sm";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Shows a spinner, keeps the button's width, and disables it. */
  loading?: boolean;
  /** Stretch to the container's width. */
  block?: boolean;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({
  variant = "default",
  size = "md",
  loading = false,
  block = false,
  type = "button",
  disabled,
  className,
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      className={cx("ob-button", className)}
      data-variant={variant}
      data-size={size}
      data-block={block || undefined}
      data-loading={loading || undefined}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      {...rest}
    >
      {loading ? (
        <>
          <span className="ob-button-spinner">
            <Spinner size="sm" label="" />
          </span>
          <span style={{ display: "contents" }}>{children}</span>
        </>
      ) : (
        children
      )}
    </button>
  );
}

/** Classes that make any element (usually a router link) look like a Button. */
export function buttonProps(options: { variant?: ButtonVariant; size?: ButtonSize; block?: boolean; className?: string } = {}) {
  return {
    className: cx("ob-button", options.className),
    "data-variant": options.variant ?? "default",
    "data-size": options.size ?? "md",
    "data-block": options.block || undefined,
  } as const;
}

export function ButtonGroup({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={className} style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap", alignItems: "center" }}>
      {children}
    </div>
  );
}
