import { featuresFromOpenApi, type Feature } from "@overbuilt/runtime";

/*
 * The tasks API, derived from the OpenAPI documents onekit generates: a page
 * per contract interface with its list views and forms. Useful for poking at
 * the API; the hand-written features are the app.
 */
const docs = import.meta.glob("@openapi/tasks/v1/*.openapi.json", { eager: true, import: "default" });

// The interfaces are named like the app's own pages (Home, Projects), so the
// nav says which is which: "Home API".
const label = (feature: Feature): Feature => {
  const nav = Array.isArray(feature.nav) ? feature.nav : feature.nav ? [feature.nav] : [];
  return { ...feature, nav: nav.map((n) => ({ ...n, label: `${n.label} API` })) };
};

export const apiExplorer = featuresFromOpenApi(docs, {
  basePath: "/api",
  section: "API explorer",
}).map(label);
