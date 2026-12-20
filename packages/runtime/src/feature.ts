import type { ComponentType, ReactNode } from "react";
import type { Params } from "./router";

/*
 * A feature is the unit an app is built from: it owns its UI, state and API
 * calls, and declares where it mounts (routes, a nav entry, shell slots). An
 * app is a list of features passed to createApp().
 */

/** Who may see a route: signed-in users, signed-out visitors, or anyone. */
export type AuthRequirement = "required" | "guest" | "any";

export interface RouteProps {
  params: Params;
  query: URLSearchParams;
}

export interface FeatureRoute {
  /** A pattern such as "/tokens", "/tokens/:id" or "/docs/*". */
  path: string;
  component: ComponentType<RouteProps>;
  /** Overrides the feature's auth for this route. */
  auth?: AuthRequirement;
  /** Overrides the feature's layout for this route. */
  layout?: string;
  /** The document title for this route; defaults to the feature's nav label. */
  title?: string;
}

export type IconComponent = ComponentType<{ className?: string }>;

export interface FeatureNav {
  label: string;
  /** Defaults to the feature's first route. */
  path?: string;
  icon?: IconComponent;
  /** Entries are grouped by section in the shell, in order of each section's lowest `order`. */
  section?: string;
  /** Lower comes first. Default 100. */
  order?: number;
  /** Highlight only on an exact path match. */
  exact?: boolean;
}

export interface Feature {
  /** Unique within an app. A later feature with the same id replaces an earlier one. */
  id: string;
  routes: FeatureRoute[];
  nav?: FeatureNav | FeatureNav[];
  /** Default for every route. Default "required". */
  auth?: AuthRequirement;
  /** A layout name the app's shell understands, such as "app" or "auth". Default "app". */
  layout?: string;
  /** Components the shell renders in named places, such as "banner". */
  slots?: Record<string, ComponentType>;
}

/** Declares a feature. It's an identity function that checks the definition early and keeps types tight. */
export function defineFeature<F extends Feature>(feature: F): F {
  if (!/^[a-z0-9][a-z0-9.-]*$/.test(feature.id)) {
    throw new Error(`feature id "${feature.id}" must be lowercase letters, digits, dots and dashes`);
  }
  for (const route of feature.routes) {
    if (!route.path.startsWith("/")) throw new Error(`feature "${feature.id}": route "${route.path}" must start with "/"`);
  }
  return feature;
}

/* ---------- What the shell receives ---------- */

export interface NavItem {
  featureId: string;
  label: string;
  path: string;
  icon?: IconComponent;
  section: string;
  order: number;
  exact: boolean;
}

export interface NavSection {
  /** "" for entries without a section. */
  section: string;
  items: NavItem[];
}

export interface ActiveRoute {
  feature: Feature;
  route: FeatureRoute;
  params: Params;
  auth: AuthRequirement;
  layout: string;
}

export interface ShellProps {
  /** The layout of the route being shown; the shell decides what each name looks like. */
  layout: string;
  nav: NavSection[];
  /** Slot components from every feature, by slot name. */
  slots: Record<string, Array<{ featureId: string; Component: ComponentType }>>;
  route: ActiveRoute | null;
  children: ReactNode;
}
