import { cx } from "@overbuilt/ui";
import type { ReactNode } from "react";

/*
 * A page fills the app's content panel with up to three parts, in order:
 * PageHeader (always), PageToolbar (views and display options), then
 * PageBody, which scrolls on its own so the bars above stay in place.
 */

/** The header bar: the title, a one-line description, and actions on the right. */
export function PageHeader({ title, description, actions }: { title: ReactNode; description?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-header">
      <div className="page-header-title">
        <h1>{title}</h1>
        {description ? (
          <p className="page-header-description" title={typeof description === "string" ? description : undefined}>
            {description}
          </p>
        ) : null}
      </div>
      {actions ? <div className="page-header-actions">{actions}</div> : null}
    </header>
  );
}

/** A bar under the header: tabs or views on the left, display options after a PageToolbarSpacer. */
export function PageToolbar({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <div className="page-toolbar" role={label ? "toolbar" : undefined} aria-label={label}>
      {children}
    </div>
  );
}

export function PageToolbarSpacer() {
  return <span className="page-toolbar-spacer" aria-hidden="true" />;
}

/**
 * The scrolling body. `narrow` suits forms and settings; `flush` drops the
 * padding for lists whose rows run edge to edge; `settings` lays each card
 * out as a section row, its title and description beside its fields.
 */
export function PageBody({
  children,
  width,
  flush,
  settings,
  className,
}: {
  children: ReactNode;
  width?: "narrow";
  flush?: boolean;
  settings?: boolean;
  className?: string;
}) {
  return (
    <div className={cx("page-body", className)} data-width={width} data-flush={flush || undefined} data-settings={settings || undefined}>
      <div className="page-body-inner">{children}</div>
    </div>
  );
}

/** A settings section: its title and explanation on the left, its controls on the right. */
export function PageSection({ title, description, children, wide, actions }: { title: ReactNode; description?: ReactNode; children: ReactNode; wide?: boolean; actions?: ReactNode }) {
  return (
    <section className="page-section" data-wide={wide || undefined}>
      <div className="page-section-head">
        <h2>{title}</h2>
        {description ? <p>{description}</p> : null}
        {actions ? <div className="page-section-actions">{actions}</div> : null}
      </div>
      <div className="page-section-body">{children}</div>
    </section>
  );
}
