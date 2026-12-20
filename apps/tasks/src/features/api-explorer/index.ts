import { featuresFromOpenApi } from "@overbuilt/runtime";

/*
 * The tasks API, derived from the OpenAPI documents onekit generates: a page
 * per contract interface with its list views and forms. Useful for poking at
 * the API; the hand-written features are the app.
 */
const docs = import.meta.glob("@openapi/tasks/v1/*.openapi.json", { eager: true, import: "default" });

export const apiExplorer = featuresFromOpenApi(docs, {
  basePath: "/api",
  section: "API explorer",
});
