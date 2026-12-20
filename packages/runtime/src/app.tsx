import { Alert, Button, Spinner, Toaster } from "@overbuilt/ui";
import { StrictMode, useEffect, useMemo, useRef, type ComponentType, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { errorMessage } from "./api";
import type { ActiveRoute, AuthRequirement, Feature, FeatureRoute, NavItem, NavSection, ShellProps } from "./feature";
import { QueryClient, QueryClientProvider } from "./query";
import { safeReturnTo, signInUrl } from "./return-to";
import { findRoute, navigate, useLocation, useSearchParams } from "./router";
import { SessionProvider, useSession } from "./session";

export interface CreateAppOptions {
  /** Shown in document titles: "Sessions · Overbuilt Accounts". */
  name: string;
  features: Feature[];
  /** Wraps every page; receives the nav, slots and the active route's layout. */
  shell: ComponentType<ShellProps>;
  /** Rendered (inside the shell) when no route matches. */
  notFound?: ComponentType;
  queryClient?: QueryClient;
}

export interface App {
  /** The whole app with its providers; render it at the root. */
  App: ComponentType;
  features: Feature[];
  nav: NavSection[];
  /** Renders the app into an element (default #root). */
  mount: (element?: Element | null) => void;
}

interface CompiledRoute extends FeatureRoute {
  feature: Feature;
}

/** Last feature with an id wins, so a hand-written feature can replace a derived one by reusing its id. */
function dedupe(features: Feature[]): Feature[] {
  const byId = new Map<string, Feature>();
  for (const f of features) {
    byId.delete(f.id);
    byId.set(f.id, f);
  }
  return [...byId.values()];
}

export function buildNav(features: Feature[]): NavSection[] {
  const items: NavItem[] = [];
  for (const feature of features) {
    const entries = feature.nav ? (Array.isArray(feature.nav) ? feature.nav : [feature.nav]) : [];
    for (const nav of entries) {
      const path = nav.path ?? feature.routes[0]?.path;
      if (!path) continue;
      items.push({
        featureId: feature.id,
        label: nav.label,
        path,
        ...(nav.icon ? { icon: nav.icon } : {}),
        section: nav.section ?? "",
        order: nav.order ?? 100,
        exact: nav.exact ?? path === "/",
      });
    }
  }
  items.sort((a, b) => a.order - b.order || a.label.localeCompare(b.label));
  const sections = new Map<string, NavItem[]>();
  for (const item of items) {
    const list = sections.get(item.section) ?? [];
    list.push(item);
    sections.set(item.section, list);
  }
  // Unsectioned entries first, then sections by their first item's order (the sort above kept that order).
  return [...sections.entries()]
    .sort(([a], [b]) => (a === "" ? -1 : b === "" ? 1 : 0))
    .map(([section, list]) => ({ section, items: list }));
}

export function createApp(options: CreateAppOptions): App {
  const features = dedupe(options.features);
  const routes: CompiledRoute[] = [];
  for (const feature of features) {
    for (const route of feature.routes) routes.push({ ...route, feature });
  }
  const nav = buildNav(features);
  const slots: ShellProps["slots"] = {};
  for (const feature of features) {
    for (const [name, Component] of Object.entries(feature.slots ?? {})) {
      (slots[name] ??= []).push({ featureId: feature.id, Component });
    }
  }
  const queryClient = options.queryClient ?? new QueryClient();
  const Shell = options.shell;
  const NotFound = options.notFound ?? DefaultNotFound;

  function Routes() {
    const location = useLocation();
    const query = useSearchParams();
    const session = useSession();
    const match = useMemo(() => findRoute(routes, location.pathname), [location.pathname]);

    const active: ActiveRoute | null = match
      ? {
          feature: match.route.feature,
          route: match.route,
          params: match.params,
          auth: match.route.auth ?? match.route.feature.auth ?? "required",
          layout: match.route.layout ?? match.route.feature.layout ?? "app",
        }
      : null;

    const title = active ? (active.route.title ?? navLabel(active.feature)) : "Not found";
    useEffect(() => {
      document.title = title ? `${title} · ${options.name}` : options.name;
    }, [title]);

    useRouteFocus(location.pathname);

    const decision = active ? guard(active.auth, session.status) : "render";
    useEffect(() => {
      if (decision === "sign-in") navigate(signInUrl(window.location.href), { replace: true });
      if (decision === "leave") navigate(safeReturnTo(query.get("return_to")), { replace: true });
    }, [decision, query]);

    let content: ReactNode;
    if (!active) content = <NotFound />;
    else if (decision === "wait" || decision === "sign-in" || decision === "leave") content = <PageLoading />;
    else if (decision === "error") content = <SessionError error={session.error} retry={session.refresh} />;
    else {
      const Page = active.route.component;
      content = <Page params={active.params} query={query} />;
    }

    const layout = active?.layout ?? "app";
    return (
      <Shell layout={layout} nav={nav} slots={slots} route={active}>
        {content}
      </Shell>
    );
  }

  function App() {
    return (
      <QueryClientProvider client={queryClient}>
        <SessionProvider>
          <Routes />
          <Toaster />
        </SessionProvider>
      </QueryClientProvider>
    );
  }

  return {
    App,
    features,
    nav,
    mount(element = document.getElementById("root")) {
      if (!element) throw new Error("createApp().mount: no element to render into");
      createRoot(element).render(
        <StrictMode>
          <App />
        </StrictMode>,
      );
    },
  };
}

function navLabel(feature: Feature): string | undefined {
  const nav = Array.isArray(feature.nav) ? feature.nav[0] : feature.nav;
  return nav?.label;
}

type Decision = "render" | "wait" | "sign-in" | "leave" | "error";

/** What to do with a route given its auth requirement and the session. */
export function guard(auth: AuthRequirement, status: "loading" | "authenticated" | "anonymous" | "error"): Decision {
  if (auth === "any") return "render";
  if (status === "loading") return "wait";
  if (status === "error") return "error";
  if (auth === "required" && status === "anonymous") return "sign-in";
  if (auth === "guest" && status === "authenticated") return "leave";
  return "render";
}

/** After client-side navigation, move focus to the main region so screen readers start at the new page. */
function useRouteFocus(pathname: string) {
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const main = document.getElementById("main-content");
    if (main && !main.contains(document.activeElement)) main.focus({ preventScroll: true });
  }, [pathname]);
}

function PageLoading() {
  return (
    <div style={{ display: "grid", placeItems: "center", minHeight: "40vh" }}>
      <Spinner size="lg" />
    </div>
  );
}

function SessionError({ error, retry }: { error: unknown; retry: () => Promise<void> }) {
  return (
    <div style={{ maxWidth: "32rem", margin: "4rem auto", padding: "0 1rem" }}>
      <Alert
        variant="destructive"
        title="We couldn't check your session"
        action={
          <Button size="sm" variant="outline" onClick={() => void retry()}>
            Try again
          </Button>
        }
      >
        {errorMessage(error)}
      </Alert>
    </div>
  );
}

function DefaultNotFound() {
  return (
    <div style={{ textAlign: "center", padding: "4rem 1rem" }}>
      <h1 style={{ fontSize: "var(--text-2xl)" }}>Page not found</h1>
      <p className="ob-muted" style={{ marginTop: "0.5rem" }}>
        The page you're looking for doesn't exist.
      </p>
    </div>
  );
}
