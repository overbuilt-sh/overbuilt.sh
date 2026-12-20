import { describe, expect, it } from "vitest";
import {
  columnsFromSchema,
  fieldFromSchema,
  fieldsFromSchema,
  humanize,
  initialValues,
  singular,
  stringOptions,
  toPayload,
  validateValues,
  type FieldSpec,
} from "./fields";
import type { JsonSchema, OpenApiDocument } from "./openapi";

const doc: OpenApiDocument = {
  openapi: "3.1.0",
  paths: {},
  components: {
    schemas: {
      Policy: {
        type: "object",
        properties: {
          permissions: { type: "array", items: { type: "string" }, minItems: 1, maxItems: 50 },
          resources: { type: "array", items: { type: "string" }, minItems: 1, maxItems: 100 },
        },
        required: ["permissions", "resources"],
      },
      CreateApiToken: {
        type: "object",
        properties: {
          name: { type: "string", minLength: 1, maxLength: 80 },
          policies: { type: "array", items: { $ref: "#/components/schemas/Policy" }, minItems: 1, maxItems: 20 },
          expires_at: { type: ["string", "null"], format: "date-time" },
        },
        required: ["name", "policies"],
      },
      Status: { type: "string", enum: ["todo", "in_progress", "done"] },
      Address: {
        type: "object",
        properties: { city: { type: "string" }, zip: { type: "string", pattern: "^[0-9]{5}$" } },
        required: ["city"],
      },
    },
  },
};

const field = (name: string, schema: JsonSchema, required = true) => fieldFromSchema(name, schema, required, doc);

describe("fieldFromSchema", () => {
  it("maps a string with length limits and a pattern", () => {
    expect(field("code", { type: "string", minLength: 6, maxLength: 6, pattern: "^[0-9]{6}$" })).toMatchObject({
      kind: "text",
      name: "code",
      label: "Code",
      required: true,
      minLength: 6,
      maxLength: 6,
      pattern: "^[0-9]{6}$",
      multiline: false,
    });
  });

  it("keeps string formats: email and date-time", () => {
    expect(field("email", { type: "string", format: "email" })).toMatchObject({ kind: "text", format: "email" });
    expect(field("due", { type: "string", format: "date-time" })).toMatchObject({ kind: "text", format: "date-time" });
  });

  it("treats a password-named string as a password", () => {
    expect(field("password", { type: "string", minLength: 10 })).toMatchObject({ kind: "text", format: "password" });
  });

  it("makes long or note-like strings multiline", () => {
    expect(field("notes", { type: "string" })).toMatchObject({ multiline: true });
    expect(field("body", { type: "string", maxLength: 5000 })).toMatchObject({ multiline: true });
  });

  it("maps numbers and integers with bounds", () => {
    expect(field("limit", { type: "integer", minimum: 1, maximum: 100 })).toMatchObject({ kind: "number", integer: true, minimum: 1, maximum: 100 });
    expect(field("ratio", { type: "number", exclusiveMinimum: 0 })).toMatchObject({ kind: "number", integer: false, minimum: 0 });
    expect(field("count", { type: "integer", exclusiveMinimum: 0 })).toMatchObject({ minimum: 1 });
  });

  it("maps booleans", () => {
    expect(field("done", { type: "boolean" })).toMatchObject({ kind: "boolean" });
  });

  it("maps enums, refs to enums and unions of string literals", () => {
    expect(field("status", { $ref: "#/components/schemas/Status" })).toMatchObject({ kind: "enum", options: ["todo", "in_progress", "done"] });
    expect(field("kind", { anyOf: [{ type: "string", const: "session" }, { type: "string", const: "api_token" }] })).toMatchObject({
      kind: "enum",
      options: ["session", "api_token"],
    });
    expect(field("kind", { type: "string", enum: ["a"] })).toMatchObject({ kind: "enum", options: ["a"] });
  });

  it("maps nullable types and unions with null", () => {
    expect(field("expires_at", { type: ["string", "null"], format: "date-time" }, false)).toMatchObject({
      kind: "text",
      format: "date-time",
      nullable: true,
      required: false,
    });
    expect(field("priority", { anyOf: [{ $ref: "#/components/schemas/Status" }, { type: "null" }] })).toMatchObject({
      kind: "enum",
      nullable: true,
      options: ["todo", "in_progress", "done"],
    });
  });

  it("maps arrays of strings with item constraints", () => {
    expect(field("tags", { type: "array", items: { type: "string", maxLength: 20 }, minItems: 1, maxItems: 5 })).toMatchObject({
      kind: "string-list",
      minItems: 1,
      maxItems: 5,
      item: { maxLength: 20 },
    });
    expect(field("statuses", { type: "array", items: { $ref: "#/components/schemas/Status" } })).toMatchObject({
      kind: "string-list",
      item: { options: ["todo", "in_progress", "done"] },
    });
  });

  it("maps nested objects", () => {
    const f = field("address", { $ref: "#/components/schemas/Address" });
    expect(f.kind).toBe("object");
    expect(f.kind === "object" && f.fields.map((x) => [x.name, x.kind, x.required])).toEqual([
      ["city", "text", true],
      ["zip", "text", false],
    ]);
  });

  it("maps arrays of objects through $ref", () => {
    const f = field("policies", { type: "array", items: { $ref: "#/components/schemas/Policy" }, minItems: 1, maxItems: 20 });
    expect(f).toMatchObject({ kind: "object-list", minItems: 1, maxItems: 20 });
    expect(f.kind === "object-list" && f.fields.map((x) => x.kind)).toEqual(["string-list", "string-list"]);
  });

  it("merges allOf and keeps the outer description", () => {
    const f = field("token", { allOf: [{ $ref: "#/components/schemas/Address" }], description: "Where" });
    expect(f).toMatchObject({ kind: "object", description: "Where" });
  });

  it("falls back to JSON for free-form objects", () => {
    expect(field("meta", { type: "object", additionalProperties: true })).toMatchObject({ kind: "json" });
  });
});

describe("fieldsFromSchema", () => {
  it("derives the CreateApiToken form", () => {
    const fields = fieldsFromSchema({ $ref: "#/components/schemas/CreateApiToken" }, doc);
    expect(fields.map((f) => [f.name, f.kind, f.required])).toEqual([
      ["name", "text", true],
      ["policies", "object-list", true],
      ["expires_at", "text", false],
    ]);
  });

  it("puts required fields first", () => {
    const fields = fieldsFromSchema({ type: "object", properties: { a: { type: "string" }, b: { type: "string" }, c: { type: "string" } }, required: ["c"] });
    expect(fields.map((f) => f.name)).toEqual(["c", "a", "b"]);
  });

  it("skips readOnly properties", () => {
    const fields = fieldsFromSchema({ type: "object", properties: { id: { type: "string", readOnly: true }, name: { type: "string" } } });
    expect(fields.map((f) => f.name)).toEqual(["name"]);
  });
});

describe("values", () => {
  const fields = fieldsFromSchema({ $ref: "#/components/schemas/CreateApiToken" }, doc);

  it("starts required object lists with one row", () => {
    expect(initialValues(fields)).toEqual({ name: "", policies: [{ permissions: [], resources: [] }], expires_at: "" });
  });

  it("fills values from an existing object", () => {
    const values = initialValues(fields, { name: "ci", policies: [{ permissions: ["a"], resources: ["*"] }], expires_at: null });
    expect(values).toEqual({ name: "ci", policies: [{ permissions: ["a"], resources: ["*"] }], expires_at: "" });
  });

  it("reports errors by dotted path", () => {
    const errors = validateValues(fields, initialValues(fields));
    expect(errors).toEqual({
      name: "Name is required.",
      "policies.0.permissions": "Add at least one.",
      "policies.0.resources": "Add at least one.",
    });
  });

  it("checks length, email, pattern and number bounds", () => {
    const specs: FieldSpec[] = [
      field("password", { type: "string", minLength: 10 }),
      field("email", { type: "string", format: "email" }),
      field("zip", { type: "string", pattern: "^[0-9]{5}$" }),
      field("limit", { type: "integer", minimum: 1, maximum: 10 }),
      field("status", { $ref: "#/components/schemas/Status" }),
    ];
    expect(validateValues(specs, { password: "short", email: "nope", zip: "12a45", limit: "11", status: "" })).toEqual({
      password: "Use at least 10 characters.",
      email: "Enter a valid email address.",
      zip: "Zip isn't in the expected format.",
      limit: "Must be at most 10.",
      status: "Choose a status.",
    });
    expect(validateValues(specs, { password: "long enough!", email: "a@b.co", zip: "12345", limit: "3", status: "done" })).toEqual({});
  });

  it("builds the request body, dropping empty optional fields and converting dates", () => {
    const body = toPayload(fields, {
      name: "deploy",
      policies: [{ permissions: ["tasks.tasks.read"], resources: ["*"] }],
      expires_at: "",
    });
    expect(body).toEqual({ name: "deploy", policies: [{ permissions: ["tasks.tasks.read"], resources: ["*"] }] });

    const dated = toPayload(fields, { name: "x", policies: [], expires_at: "2030-01-02T03:04" });
    expect(dated.expires_at).toBe(new Date("2030-01-02T03:04").toISOString());
  });

  it("sends null for cleared nullable fields when asked (PATCH)", () => {
    expect(toPayload(fields, { name: "x", policies: [], expires_at: "" }, { nulls: true })).toMatchObject({ expires_at: null });
  });

  it("converts numbers and booleans", () => {
    const specs = [field("limit", { type: "integer" }, false), field("done", { type: "boolean" })];
    expect(toPayload(specs, { limit: "5", done: true })).toEqual({ limit: 5, done: true });
    expect(toPayload(specs, { limit: "", done: false })).toEqual({ done: false });
  });
});

describe("columnsFromSchema", () => {
  it("puts the name first and the id last, skipping nested objects", () => {
    const columns = columnsFromSchema({
      type: "object",
      properties: {
        id: { type: "string" },
        prefix: { type: "string" },
        policies: { type: "array", items: { type: "object", properties: {} } },
        created_at: { type: "string", format: "date-time" },
        name: { type: "string" },
        current: { type: "boolean" },
        owner: { type: "object", properties: { id: { type: "string" } } },
      },
    });
    expect(columns.map((c) => [c.key, c.kind])).toEqual([
      ["name", "text"],
      ["prefix", "code"],
      ["policies", "count"],
      ["created_at", "date"],
      ["current", "boolean"],
      ["id", "code"],
    ]);
  });
});

describe("helpers", () => {
  it("humanizes names", () => {
    expect(humanize("display_name")).toBe("Display name");
    expect(humanize("expiresAt")).toBe("Expires at");
    expect(humanize("user_id")).toBe("User ID");
    expect(humanize("listTokens")).toBe("List tokens");
  });

  it("singularizes labels", () => {
    expect(singular("Policies")).toBe("Policy");
    expect(singular("Tokens")).toBe("Token");
    expect(singular("Status")).toBe("Status");
  });

  it("reads string options", () => {
    expect(stringOptions({ type: "string" })).toBeUndefined();
    expect(stringOptions({ oneOf: [{ const: "a" }, { const: "b" }, { type: "null" }] })).toEqual(["a", "b"]);
    expect(stringOptions({ anyOf: [{ const: "a" }, { type: "integer" }] })).toBeUndefined();
  });
});
