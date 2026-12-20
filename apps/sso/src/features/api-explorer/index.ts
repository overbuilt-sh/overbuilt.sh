import { featuresFromOpenApi } from "@overbuilt/runtime";

/*
 * The schema-driven features: identity's Tokens and Sessions interfaces,
 * derived entirely from the OpenAPI documents onekit generates, with no
 * hand-written UI. Wiring another service is one more glob.
 *
 * Signing in and out are dropped here (`false`) because the hand-written
 * sign-in feature owns them, and doing them from a developer page would end
 * the session you're using.
 */
const docs = import.meta.glob("@openapi/identity/v1/{Tokens,Sessions}.openapi.json", { eager: true, import: "default" });

export const apiExplorer = featuresFromOpenApi(docs, {
  basePath: "/api",
  section: "API explorer",
  overrides: {
    Sessions_signInWithPassword: false,
    Sessions_signInWithEmailCode: false,
    Sessions_signOut: false,
  },
});
