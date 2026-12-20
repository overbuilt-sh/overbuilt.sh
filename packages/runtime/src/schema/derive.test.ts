import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { fillPath, groupOperations, modelFromDocs, operationFields, queryKeyFor, slugify } from "./derive";
import { collectOperations, normalizeDocs, type OpenApiDocument } from "./openapi";

const ok = (ref: string) => ({ "200": { description: "OK", content: { "application/json": { schema: { $ref: ref } } } } });

const doc: OpenApiDocument = {
  openapi: "3.1.0",
  tags: [{ name: "Projects", description: "Lists of tasks." }],
  paths: {
    "/tasks/v1/projects": {
      get: { operationId: "Projects_list", tags: ["Projects"], responses: ok("#/components/schemas/ProjectList") },
      post: {
        operationId: "Projects_create",
        tags: ["Projects"],
        requestBody: { required: true, content: { "application/json": { schema: { $ref: "#/components/schemas/CreateProject" } } } },
        responses: ok("#/components/schemas/Project"),
      },
    },
    "/tasks/v1/projects/{id}": {
      patch: {
        operationId: "Projects_update",
        tags: ["Projects"],
        parameters: [{ in: "path", name: "id", required: true, schema: { type: "string" } }],
        requestBody: { content: { "application/json": { schema: { $ref: "#/components/schemas/CreateProject" } } } },
        responses: ok("#/components/schemas/Project"),
      },
      delete: {
        operationId: "Projects_delete",
        tags: ["Projects"],
        parameters: [{ in: "path", name: "id", required: true, schema: { type: "string" } }],
        responses: { "204": { description: "No content" } },
      },
    },
    "/tasks/v1/projects/archive": {
      post: { operationId: "Projects_archiveAll", tags: ["Projects"], responses: ok("#/components/schemas/Project") },
    },
    "/tasks/v1/settings": {
      get: { operationId: "Settings_get", tags: ["Settings"], responses: ok("#/components/schemas/Settings") },
      patch: {
        operationId: "Settings_update",
        tags: ["Settings"],
        requestBody: { content: { "application/json": { schema: { $ref: "#/components/schemas/Settings" } } } },
        responses: ok("#/components/schemas/Settings"),
      },
    },
    "/tasks/v1/search": {
      get: {
        operationId: "Search_run",
        tags: ["Search"],
        parameters: [{ in: "query", name: "q", required: true, schema: { type: "string", minLength: 1 } }],
        responses: ok("#/components/schemas/ProjectList"),
      },
    },
  },
  components: {
    schemas: {
      Project: { type: "object", properties: { id: { type: "string" }, name: { type: "string" } }, required: ["id", "name"] },
      ProjectList: {
        type: "object",
        properties: { projects: { type: "array", items: { $ref: "#/components/schemas/Project" } }, next: { type: "string" } },
        required: ["projects"],
      },
      CreateProject: { type: "object", properties: { name: { type: "string", minLength: 1 } }, required: ["name"] },
      Settings: { type: "object", properties: { theme: { type: "string", enum: ["light", "dark"] } } },
    },
  },
};

describe("groupOperations", () => {
  const groups = groupOperations(collectOperations(doc));
  const byTag = Object.fromEntries(groups.map((g) => [g.tag, g]));

  it("groups by tag and service", () => {
    expect(groups.map((g) => `${g.service}/${g.tag}`)).toEqual(["tasks/Projects", "tasks/Settings", "tasks/Search"]);
    expect(byTag.Projects?.description).toBe("Lists of tasks.");
  });

  it("turns a list GET into a resource with create, update and delete", () => {
    const resource = byTag.Projects!.resources[0]!;
    expect(resource.label).toBe("Projects");
    expect(resource.itemsKey).toBe("projects");
    expect(resource.create?.id).toBe("Projects_create");
    expect(resource.update).toMatchObject({ param: "id" });
    expect(resource.update?.op.id).toBe("Projects_update");
    expect(resource.remove?.op.id).toBe("Projects_delete");
    expect(resource.columns.map((c) => c.key)).toEqual(["name", "id"]);
  });

  it("leaves other operations standalone with a kind", () => {
    expect(byTag.Projects!.operations.map((o) => [o.op.id, o.kind])).toEqual([["Projects_archiveAll", "action"]]);
    expect(byTag.Search!.resources).toEqual([]);
    expect(byTag.Search!.operations.map((o) => [o.op.id, o.kind])).toEqual([["Search_run", "query"]]);
  });

  it("prefills a PATCH form from the GET on the same path and hides that GET", () => {
    const settings = byTag.Settings!;
    expect(settings.operations.map((o) => [o.op.id, o.kind, o.prefill?.id])).toEqual([["Settings_update", "form", "Settings_get"]]);
  });
});

describe("operation helpers", () => {
  const ops = collectOperations(doc);

  it("collects params and resolves bodies", () => {
    const update = ops.find((o) => o.id === "Projects_update")!;
    expect(update.pathParams.map((p) => p.name)).toEqual(["id"]);
    expect(update.body?.properties?.name).toBeDefined();
    const fields = operationFields(update);
    expect(fields.params.map((f) => [f.name, f.required])).toEqual([["id", true]]);
    expect(fields.body.map((f) => f.name)).toEqual(["name"]);
  });

  it("fills paths and builds cache keys", () => {
    expect(fillPath("/tasks/v1/projects/{id}", { id: "a/b" })).toBe("/tasks/v1/projects/a%2Fb");
    expect(queryKeyFor("/identity/v1/tokens")).toEqual(["api", "identity", "tokens"]);
    expect(queryKeyFor("/identity/v1/tokens/{id}")).toEqual(["api", "identity", "tokens"]);
    expect(slugify("ExampleService")).toBe("example-service");
  });

  it("normalizes an import.meta.glob result", () => {
    expect(normalizeDocs({ "./b.json": { default: doc }, "./a.json": doc })).toHaveLength(2);
    expect(normalizeDocs(doc)).toEqual([doc]);
  });
});

// The real identity contract, when `make contracts` has generated it.
const tokensPath = fileURLToPath(new URL("../../../../gen/openapi/identity/v1/Tokens.openapi.json", import.meta.url));
const sessionsPath = fileURLToPath(new URL("../../../../gen/openapi/identity/v1/Sessions.openapi.json", import.meta.url));

describe.skipIf(!existsSync(tokensPath))("identity contract", () => {
  const read = (p: string) => JSON.parse(readFileSync(p, "utf8")) as OpenApiDocument;
  const groups = modelFromDocs([read(tokensPath), read(sessionsPath)]);

  it("derives tokens and permissions lists, token create and revoke", () => {
    const tokens = groups.find((g) => g.tag === "Tokens")!;
    expect(tokens.resources.map((r) => r.path)).toEqual(["/identity/v1/permissions", "/identity/v1/tokens"]);
    const tokenResource = tokens.resources[1]!;
    expect(tokenResource.create?.id).toBe("Tokens_createToken");
    expect(tokenResource.remove?.op.id).toBe("Tokens_revokeToken");
    const body = operationFields(tokenResource.create!).body;
    expect(body.map((f) => [f.name, f.kind])).toEqual([
      ["expires_at", "text"],
      ["name", "text"],
      ["policies", "object-list"],
    ]);
  });

  it("derives the sessions list with revoke, and sign-in forms", () => {
    const sessions = groups.find((g) => g.tag === "Sessions")!;
    expect(sessions.resources.map((r) => [r.path, r.remove?.op.id])).toEqual([["/identity/v1/sessions", "Sessions_revokeSession"]]);
    expect(sessions.operations.map((o) => [o.op.id, o.kind])).toEqual(
      expect.arrayContaining([
        ["Sessions_requestEmailCode", "form"],
        ["Sessions_signOut", "action"],
      ]),
    );
  });
});
