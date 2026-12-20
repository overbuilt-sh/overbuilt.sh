/*
 * Just enough of OpenAPI 3.1 to read onekit's documents: operations, their
 * parameters, JSON request bodies and success responses, with local $refs
 * resolved against the document.
 */

export interface JsonSchema {
  $ref?: string;
  type?: string | string[];
  format?: string;
  description?: string;
  title?: string;
  properties?: Record<string, JsonSchema>;
  required?: string[];
  items?: JsonSchema;
  enum?: unknown[];
  const?: unknown;
  anyOf?: JsonSchema[];
  oneOf?: JsonSchema[];
  allOf?: JsonSchema[];
  minLength?: number;
  maxLength?: number;
  pattern?: string;
  minimum?: number;
  maximum?: number;
  exclusiveMinimum?: number;
  exclusiveMaximum?: number;
  minItems?: number;
  maxItems?: number;
  default?: unknown;
  nullable?: boolean;
  readOnly?: boolean;
  additionalProperties?: boolean | JsonSchema;
}

export interface OpenApiParameter {
  name: string;
  in: "path" | "query" | "header" | "cookie";
  required?: boolean;
  description?: string;
  schema?: JsonSchema;
}

interface MediaType {
  schema?: JsonSchema;
}

export interface OpenApiOperation {
  operationId?: string;
  summary?: string;
  description?: string;
  tags?: string[];
  parameters?: OpenApiParameter[];
  requestBody?: { required?: boolean; content?: Record<string, MediaType> };
  responses?: Record<string, { description?: string; content?: Record<string, MediaType> }>;
}

export type HttpMethod = "get" | "post" | "put" | "patch" | "delete";
export const HTTP_METHODS: HttpMethod[] = ["get", "post", "put", "patch", "delete"];

export interface OpenApiDocument {
  openapi: string;
  info?: { title?: string; version?: string; description?: string };
  paths?: Record<string, Partial<Record<HttpMethod, OpenApiOperation>> & { parameters?: OpenApiParameter[] }>;
  components?: { schemas?: Record<string, JsonSchema> };
  tags?: Array<{ name: string; description?: string }>;
}

/** An operation, flattened and resolved. */
export interface Operation {
  id: string;
  method: HttpMethod;
  path: string;
  /** The service from the path: /identity/v1/tokens → "identity". */
  service: string;
  tag: string;
  tagDescription: string | undefined;
  summary: string | undefined;
  description: string | undefined;
  pathParams: OpenApiParameter[];
  queryParams: OpenApiParameter[];
  /** The JSON request body's schema, resolved. */
  body: JsonSchema | undefined;
  bodyRequired: boolean;
  /** The success (2xx) response's JSON schema, resolved. */
  response: JsonSchema | undefined;
  doc: OpenApiDocument;
}

const MAX_DEPTH = 24;

/** Resolves $ref and merges allOf, shallowly; nested schemas are resolved as they're visited. */
export function resolveSchema(schema: JsonSchema | undefined, doc: OpenApiDocument, depth = 0): JsonSchema {
  if (!schema) return {};
  if (depth > MAX_DEPTH) return {};
  let current = schema;
  if (current.$ref) {
    const target = lookupRef(current.$ref, doc);
    const { $ref: _ignored, ...siblings } = current;
    current = { ...resolveSchema(target, doc, depth + 1), ...siblings };
  }
  if (current.allOf && current.allOf.length > 0) {
    const { allOf, ...rest } = current;
    let merged: JsonSchema = {};
    for (const part of allOf) {
      const resolved = resolveSchema(part, doc, depth + 1);
      merged = {
        ...merged,
        ...resolved,
        properties: { ...merged.properties, ...resolved.properties },
        required: [...(merged.required ?? []), ...(resolved.required ?? [])],
      };
    }
    if (merged.properties && Object.keys(merged.properties).length === 0) delete merged.properties;
    if (merged.required && merged.required.length === 0) delete merged.required;
    current = { ...merged, ...rest };
  }
  return current;
}

function lookupRef(ref: string, doc: OpenApiDocument): JsonSchema | undefined {
  if (!ref.startsWith("#/")) return undefined;
  let node: unknown = doc;
  for (const raw of ref.slice(2).split("/")) {
    const key = raw.replace(/~1/g, "/").replace(/~0/g, "~");
    if (!node || typeof node !== "object") return undefined;
    node = (node as Record<string, unknown>)[key];
  }
  return node as JsonSchema | undefined;
}

/** The schema's types, e.g. ["string", "null"] → ["string"] with nullable true. */
export function schemaTypes(schema: JsonSchema): { types: string[]; nullable: boolean } {
  const raw = schema.type === undefined ? [] : Array.isArray(schema.type) ? schema.type : [schema.type];
  const nullable = raw.includes("null") || schema.nullable === true;
  return { types: raw.filter((t) => t !== "null"), nullable };
}

function jsonContent(content: Record<string, MediaType> | undefined): JsonSchema | undefined {
  if (!content) return undefined;
  const key = Object.keys(content).find((k) => k === "application/json" || k.endsWith("+json"));
  return key ? content[key]?.schema : undefined;
}

export function serviceOf(path: string): string {
  return path.split("/").filter(Boolean)[0] ?? "api";
}

/** Every operation in a document, in path order. */
export function collectOperations(doc: OpenApiDocument): Operation[] {
  const tagDescriptions = new Map((doc.tags ?? []).map((t) => [t.name, t.description]));
  const out: Operation[] = [];
  for (const [path, item] of Object.entries(doc.paths ?? {})) {
    for (const method of HTTP_METHODS) {
      const op = item[method];
      if (!op) continue;
      const params = [...(item.parameters ?? []), ...(op.parameters ?? [])];
      const success = Object.entries(op.responses ?? {})
        .filter(([status]) => /^2\d\d$/.test(status))
        .sort(([a], [b]) => a.localeCompare(b))[0]?.[1];
      const body = jsonContent(op.requestBody?.content);
      const response = jsonContent(success?.content);
      const tag = op.tags?.[0] ?? doc.info?.title ?? serviceOf(path);
      out.push({
        id: op.operationId ?? `${method}_${path}`,
        method,
        path,
        service: serviceOf(path),
        tag,
        tagDescription: tagDescriptions.get(tag),
        summary: op.summary,
        description: op.description,
        pathParams: params.filter((p) => p.in === "path"),
        queryParams: params.filter((p) => p.in === "query"),
        body: body ? resolveSchema(body, doc) : undefined,
        bodyRequired: op.requestBody?.required ?? false,
        response: response ? resolveSchema(response, doc) : undefined,
        doc,
      });
    }
  }
  return out;
}

/** Turns an import.meta.glob result, a list, or one document into a list of documents. */
export function normalizeDocs(docs: OpenApiDocument | OpenApiDocument[] | Record<string, unknown>): OpenApiDocument[] {
  if (Array.isArray(docs)) return docs;
  if ("openapi" in docs && typeof docs.openapi === "string") return [docs as OpenApiDocument];
  return Object.entries(docs)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([, value]) => (value && typeof value === "object" && "default" in value ? (value as { default: unknown }).default : value))
    .filter((d): d is OpenApiDocument => Boolean(d && typeof d === "object" && "openapi" in d));
}
