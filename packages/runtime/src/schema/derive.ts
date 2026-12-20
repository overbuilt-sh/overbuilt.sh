import { columnsFromSchema, fieldsFromSchema, humanize, type Column, type FieldSpec } from "./fields";
import { collectOperations, resolveSchema, schemaTypes, type JsonSchema, type OpenApiDocument, type OpenApiParameter, type Operation } from "./openapi";

/*
 * Reads operations into the shapes the generic views render:
 *
 * - a resource: a GET returning an object with an array (the list), plus the
 *   POST on the same path (create) and PATCH/PUT/DELETE on `<path>/{param}`
 *   (row actions);
 * - everything else is a standalone operation: a GET with no params is shown
 *   as a read-only object, other operations as forms or confirmed actions.
 *
 * Operations are grouped by their first tag (a TypeSpec interface), and each
 * group becomes one feature.
 */

export interface ResourceModel {
  /** The collection path, e.g. /identity/v1/tokens. */
  path: string;
  label: string;
  list: Operation;
  /** The array property of the list response, e.g. "tokens". */
  itemsKey: string;
  itemSchema: JsonSchema | undefined;
  columns: Column[];
  create: Operation | undefined;
  update: { op: Operation; param: string } | undefined;
  remove: { op: Operation; param: string } | undefined;
}

export type StandaloneKind = "read" | "query" | "form" | "action";

export interface StandaloneModel {
  op: Operation;
  kind: StandaloneKind;
  /** For PATCH/PUT forms: the GET on the same path whose result fills the form. */
  prefill: Operation | undefined;
}

export interface GroupModel {
  service: string;
  tag: string;
  label: string;
  description: string | undefined;
  resources: ResourceModel[];
  operations: StandaloneModel[];
}

/** The array property of a list response: the first required array, else the first array. */
export function listItems(response: JsonSchema | undefined, doc: OpenApiDocument): { key: string; item: JsonSchema | undefined } | undefined {
  if (!response) return undefined;
  const s = resolveSchema(response, doc);
  if (schemaTypes(s).types[0] !== "object" && !s.properties) return undefined;
  const arrays = Object.entries(s.properties ?? {}).filter(([, p]) => schemaTypes(resolveSchema(p, doc)).types[0] === "array");
  if (arrays.length === 0) return undefined;
  const required = new Set(s.required ?? []);
  const [key, prop] = arrays.find(([k]) => required.has(k)) ?? arrays[0]!;
  const items = resolveSchema(prop, doc).items;
  return { key, item: items ? resolveSchema(items, doc) : undefined };
}

export function isListOperation(op: Operation): boolean {
  return op.method === "get" && op.pathParams.length === 0 && !op.queryParams.some((p) => p.required) && listItems(op.response, op.doc) !== undefined;
}

/** `${base}/{param}` → "param", for a path exactly one templated segment below base. */
function itemParam(base: string, path: string): string | undefined {
  if (!path.startsWith(`${base}/`)) return undefined;
  const rest = path.slice(base.length + 1);
  const m = /^\{([^}/]+)\}$/.exec(rest);
  return m?.[1];
}

function lastSegment(path: string): string {
  return path.split("/").filter((s) => s && !s.startsWith("{")).pop() ?? path;
}

export function groupOperations(ops: Operation[]): GroupModel[] {
  const byTag = new Map<string, Operation[]>();
  for (const op of ops) {
    const key = `${op.service}\u0000${op.tag}`;
    const list = byTag.get(key) ?? [];
    list.push(op);
    byTag.set(key, list);
  }
  const groups: GroupModel[] = [];
  for (const list of byTag.values()) {
    const first = list[0]!;
    const used = new Set<Operation>();
    const resources: ResourceModel[] = [];
    for (const op of list.filter(isListOperation)) {
      const items = listItems(op.response, op.doc)!;
      used.add(op);
      const create = list.find((o) => o.method === "post" && o.path === op.path && !used.has(o));
      if (create) used.add(create);
      let update: ResourceModel["update"];
      let remove: ResourceModel["remove"];
      for (const o of list) {
        if (used.has(o)) continue;
        const param = itemParam(op.path, o.path);
        if (!param) continue;
        if (o.method === "delete" && !remove) {
          remove = { op: o, param };
          used.add(o);
        } else if ((o.method === "patch" || o.method === "put") && !update) {
          update = { op: o, param };
          used.add(o);
        }
      }
      resources.push({
        path: op.path,
        label: humanize(lastSegment(op.path)),
        list: op,
        itemsKey: items.key,
        itemSchema: items.item,
        columns: columnsFromSchema(items.item, op.doc),
        create,
        update,
        remove,
      });
    }
    const operations: StandaloneModel[] = list
      .filter((op) => !used.has(op))
      .map((op) => {
        const hasInputs = op.pathParams.length > 0 || op.queryParams.length > 0;
        let kind: StandaloneKind;
        if (op.method === "get") kind = hasInputs ? "query" : "read";
        else if (op.method === "delete") kind = hasInputs ? "form" : "action";
        else kind = op.body || hasInputs ? "form" : "action";
        const prefill = op.method === "patch" || op.method === "put" ? list.find((o) => o.method === "get" && o.path === op.path) : undefined;
        return { op, kind, prefill };
      });
    // A GET that only exists to prefill an edit form isn't shown on its own.
    const prefills = new Set(operations.map((o) => o.prefill).filter(Boolean));
    groups.push({
      service: first.service,
      tag: first.tag,
      label: humanize(first.tag),
      description: first.tagDescription,
      resources,
      operations: operations.filter((o) => !prefills.has(o.op)),
    });
  }
  return groups;
}

export function modelFromDocs(docs: OpenApiDocument[], include: (op: Operation) => boolean = () => true): GroupModel[] {
  return groupOperations(docs.flatMap(collectOperations).filter(include));
}

/** The fields an operation's form needs: path params, query params, then the body's properties. */
export function operationFields(op: Operation): { params: FieldSpec[]; query: FieldSpec[]; body: FieldSpec[] } {
  const paramField = (p: OpenApiParameter) => {
    const schema = { ...(p.schema ?? { type: "string" }), ...(p.description ? { description: p.description } : {}) };
    return fieldsFromSchema({ type: "object", properties: { [p.name]: schema }, required: p.required || p.in === "path" ? [p.name] : [] }, op.doc)[0]!;
  };
  return {
    params: op.pathParams.map(paramField),
    query: op.queryParams.map(paramField),
    body: op.body ? fieldsFromSchema(op.body, op.doc) : [],
  };
}

/** Fills a path's {params}. */
export function fillPath(path: string, params: Record<string, unknown>): string {
  return path.replace(/\{([^}]+)\}/g, (_, name: string) => encodeURIComponent(String(params[name] ?? "")));
}

/** "/identity/v1/tokens/{id}" → ["api", "identity", "tokens"]: the cache key for a collection. */
export function queryKeyFor(path: string): string[] {
  const parts = path.split("/").filter((s) => s && !s.startsWith("{"));
  // Drop the version segment so keys survive a v2.
  return ["api", ...parts.filter((s, i) => !(i === 1 && /^v\d+$/.test(s)))];
}

export function slugify(text: string): string {
  return text
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}
