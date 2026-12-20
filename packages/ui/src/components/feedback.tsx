import type { CSSProperties, HTMLAttributes, ReactNode, TdHTMLAttributes, ThHTMLAttributes } from "react";
import { cx } from "../cx";
import { AlertCircleIcon, AlertTriangleIcon, CheckCircleIcon, InfoIcon, LoaderIcon } from "../icons";

/* ---------- Card ---------- */

export function Card({ className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cx("ob-card", className)} {...rest} />;
}

export function CardHeader({ className, actions, children, ...rest }: HTMLAttributes<HTMLDivElement> & { actions?: ReactNode }) {
  if (actions) {
    return (
      <div className={cx("ob-card-header", className)} data-actions="true" {...rest}>
        <div style={{ display: "grid", gap: "0.375rem", minWidth: 0 }}>{children}</div>
        <div style={{ display: "flex", gap: "var(--space-2)" }}>{actions}</div>
      </div>
    );
  }
  return (
    <div className={cx("ob-card-header", className)} {...rest}>
      {children}
    </div>
  );
}

export function CardTitle({ className, as: As = "h3", ...rest }: HTMLAttributes<HTMLHeadingElement> & { as?: "h1" | "h2" | "h3" | "h4" }) {
  return <As className={cx("ob-card-title", className)} {...rest} />;
}

export function CardDescription({ className, ...rest }: HTMLAttributes<HTMLParagraphElement>) {
  return <p className={cx("ob-card-description", className)} {...rest} />;
}

export function CardContent({ className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cx("ob-card-content", className)} {...rest} />;
}

export function CardFooter({ className, align, ...rest }: HTMLAttributes<HTMLDivElement> & { align?: "end" | "between" }) {
  return <div className={cx("ob-card-footer", className)} data-align={align} {...rest} />;
}

/* ---------- Badge ---------- */

export type BadgeVariant = "default" | "secondary" | "outline" | "success" | "warning" | "destructive" | "info";

export function Badge({
  variant = "secondary",
  dot,
  className,
  children,
  ...rest
}: HTMLAttributes<HTMLSpanElement> & { variant?: BadgeVariant; dot?: boolean }) {
  return (
    <span className={cx("ob-badge", className)} data-variant={variant} {...rest}>
      {dot ? <span className="ob-badge-dot" aria-hidden="true" /> : null}
      {children}
    </span>
  );
}

/* ---------- Alert ---------- */

export type AlertVariant = "default" | "info" | "success" | "warning" | "destructive";

const alertIcons: Record<AlertVariant, ReactNode> = {
  default: <InfoIcon />,
  info: <InfoIcon />,
  success: <CheckCircleIcon />,
  warning: <AlertTriangleIcon />,
  destructive: <AlertCircleIcon />,
};

export interface AlertProps extends Omit<HTMLAttributes<HTMLDivElement>, "title"> {
  variant?: AlertVariant;
  title?: ReactNode;
  icon?: ReactNode;
  action?: ReactNode;
}

export function Alert({ variant = "default", title, icon, action, className, children, role, ...rest }: AlertProps) {
  return (
    <div
      className={cx("ob-alert", className)}
      data-variant={variant}
      role={role ?? (variant === "destructive" ? "alert" : "status")}
      {...rest}
    >
      {icon ?? alertIcons[variant]}
      <div className="ob-alert-body">
        {title ? <div className="ob-alert-title">{title}</div> : null}
        {children ? <div className="ob-alert-description">{children}</div> : null}
      </div>
      {action ? <div className="ob-alert-action">{action}</div> : <span />}
    </div>
  );
}

/* ---------- Separator ---------- */

export function Separator({
  orientation = "horizontal",
  label,
  className,
  style,
}: {
  orientation?: "horizontal" | "vertical";
  label?: ReactNode;
  className?: string;
  style?: CSSProperties;
}) {
  if (label) {
    return (
      <div className={cx("ob-separator-label", className)} role="separator" style={style}>
        {label}
      </div>
    );
  }
  return (
    <div
      className={cx("ob-separator", className)}
      data-orientation={orientation}
      role="separator"
      aria-orientation={orientation}
      style={style}
    />
  );
}

/* ---------- Avatar ---------- */

export function initials(name: string): string {
  const words = name
    .replace(/@.*$/, "")
    .split(/[\s._-]+/)
    .filter(Boolean);
  if (words.length === 0) return "?";
  const first = words[0]!.charAt(0);
  const last = words.length > 1 ? words[words.length - 1]!.charAt(0) : (words[0]!.charAt(1) ?? "");
  return (first + last).toUpperCase();
}

export function Avatar({
  name,
  size = "md",
  className,
  label,
}: {
  name: string;
  size?: "sm" | "md" | "lg" | "xl";
  className?: string;
  /** Accessible name; omit when the name is shown next to the avatar. */
  label?: string;
}) {
  return (
    <span
      className={cx("ob-avatar", className)}
      data-size={size}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      {initials(name)}
    </span>
  );
}

/* ---------- Spinner and skeleton ---------- */

export function Spinner({ size = "md", label = "Loading", className }: { size?: "sm" | "md" | "lg"; label?: string; className?: string }) {
  return (
    <span role={label ? "status" : undefined} style={{ display: "inline-flex" }}>
      <LoaderIcon className={cx("ob-spinner", className)} data-size={size} />
      {label ? <span className="ob-sr-only">{label}</span> : null}
    </span>
  );
}

export function Skeleton({
  width,
  height = "1rem",
  radius,
  className,
  style,
}: {
  width?: CSSProperties["width"];
  height?: CSSProperties["height"];
  radius?: CSSProperties["borderRadius"];
  className?: string;
  style?: CSSProperties;
}) {
  return <span className={cx("ob-skeleton", className)} style={{ width, height, borderRadius: radius, ...style }} aria-hidden="true" />;
}

/* ---------- Kbd ---------- */

export function Kbd({ className, ...rest }: HTMLAttributes<HTMLElement>) {
  return <kbd className={cx("ob-kbd", className)} {...rest} />;
}

/* ---------- Empty state ---------- */

export function EmptyState({
  icon,
  title,
  description,
  action,
  bordered = true,
  className,
}: {
  icon?: ReactNode;
  title: ReactNode;
  description?: ReactNode;
  action?: ReactNode;
  bordered?: boolean;
  className?: string;
}) {
  return (
    <div className={cx("ob-empty", className)} data-bordered={bordered || undefined}>
      {icon ? <div className="ob-empty-icon">{icon}</div> : null}
      <p className="ob-empty-title">{title}</p>
      {description ? <p className="ob-empty-description">{description}</p> : null}
      {action ? <div className="ob-empty-action">{action}</div> : null}
    </div>
  );
}

/* ---------- Table ---------- */

export function Table({ className, children, label, ...rest }: HTMLAttributes<HTMLTableElement> & { label?: string }) {
  return (
    // The wrapper scrolls sideways so a wide table never widens the page.
    <div className="ob-table-wrap" role="region" aria-label={label} tabIndex={label ? 0 : undefined}>
      <table className={cx("ob-table", className)} {...rest}>
        {children}
      </table>
    </div>
  );
}

export const TableHead = (props: HTMLAttributes<HTMLTableSectionElement>) => <thead {...props} />;
export const TableBody = (props: HTMLAttributes<HTMLTableSectionElement>) => <tbody {...props} />;
export const TableRow = (props: HTMLAttributes<HTMLTableRowElement>) => <tr {...props} />;

export function TableHeader({ align, ...rest }: ThHTMLAttributes<HTMLTableCellElement> & { align?: "left" | "right" }) {
  return <th scope="col" data-align={align} {...rest} />;
}

export function TableCell({ align, ...rest }: TdHTMLAttributes<HTMLTableCellElement> & { align?: "left" | "right" }) {
  return <td data-align={align} {...rest} />;
}
