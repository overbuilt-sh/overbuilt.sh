import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@overbuilt/ui";
import type { ReactNode } from "react";

export function PageHeader({ title, description, actions }: { title: ReactNode; description?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-header">
      <div>
        <h1>{title}</h1>
        {description ? <p>{description}</p> : null}
      </div>
      {actions ? <div className="page-header-actions">{actions}</div> : null}
    </header>
  );
}

/** The single centered card of the sign-in, sign-up and email landing pages. */
export function AuthCard({
  title,
  description,
  icon,
  tone,
  children,
  footer,
}: {
  title: ReactNode;
  description?: ReactNode;
  icon?: ReactNode;
  tone?: "success" | "destructive";
  children?: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <Card className="auth-card">
      <CardHeader>
        {icon ? (
          <div className="auth-icon" data-tone={tone}>
            {icon}
          </div>
        ) : null}
        <CardTitle as="h1">{title}</CardTitle>
        {description ? <CardDescription>{description}</CardDescription> : null}
      </CardHeader>
      {children ? <CardContent>{children}</CardContent> : <div style={{ height: "var(--space-6)" }} />}
      {footer ? <CardFooter style={{ justifyContent: "center" }}>{footer}</CardFooter> : null}
    </Card>
  );
}

/** Runs a one-shot request once per key, even under StrictMode's double effects. */
const once = new Map<string, Promise<unknown>>();
export function runOnce<T>(key: string, fn: () => Promise<T>): Promise<T> {
  let promise = once.get(key) as Promise<T> | undefined;
  if (!promise) {
    promise = fn();
    once.set(key, promise);
  }
  return promise;
}
