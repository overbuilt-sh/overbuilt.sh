import { resolveSchema, schemaTypes, type JsonSchema, type OpenApiDocument } from "./openapi";

/*
 * JSON Schema → form fields. Pure functions, so the whole mapping is unit
 * tested: fieldsFromSchema() describes the form, initialValues() fills it,
 * validateValues() checks it like the server would, and toPayload() turns it
 * back into the request body.
 */

interface FieldBase {
  name: string;
  label: string;
  description: string | undefined;
  required: boolean;
  nullable: boolean;
}

export interface TextField extends FieldBase {
  kind: "text";
  /** "email", "date-time", "date", "uri", "password", ... */
  format: string | undefined;
  minLength: number | undefined;
  maxLength: number | undefined;
  pattern: string | undefined;
  multiline: boolean;
}

export interface NumberField extends FieldBase {
  kind: "number";
  integer: boolean;
  minimum: number | undefined;
  maximum: number | undefined;
}

export interface BooleanField extends FieldBase {
  kind: "boolean";
}

export interface EnumField extends FieldBase {
  kind: "enum";
  options: string[];
}

export interface StringListField extends FieldBase {
  kind: "string-list";
  minItems: number | undefined;
  maxItems: number | undefined;
  /** Constraints on each item. */
  item: { format: string | undefined; pattern: string | undefined; minLength: number | undefined; maxLength: number | undefined; options: string[] | undefined };
}

export interface ObjectField extends FieldBase {
  kind: "object";
  fields: FieldSpec[];
}

export interface ObjectListField extends FieldBase {
  kind: "object-list";
  fields: FieldSpec[];
  minItems: number | undefined;
  maxItems: number | undefined;
}

/** Anything we can't render as a control: edited as JSON text. */
export interface JsonField extends FieldBase {
  kind: "json";
}

export type FieldSpec = TextField | NumberField | BooleanField | EnumField | StringListField | ObjectField | ObjectListField | JsonField;

export type FieldValue = string | boolean | string[] | FormValues | FormValues[];
export interface FormValues {
  [name: string]: FieldValue;
}

const ACRONYMS = new Set(["id", "url", "uri", "api", "ip", "ttl", "mcp", "otp", "ui"]);

/** "display_name" → "Display name", "expiresAt" → "Expires at", "user_id" → "User ID". */
export function humanize(name: string): string {
  const words = name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .split(/[\s_\-.]+/)
    .filter(Boolean)
    .map((w) => w.toLowerCase());
  return words
    .map((w, i) => (ACRONYMS.has(w) ? w.toUpperCase() : i === 0 ? w.charAt(0).toUpperCase() + w.slice(1) : w))
    .join(" ");
}

/** String literal options from enum, const, or a union of string literals; undefined if the schema isn't one. */
export function stringOptions(schema: JsonSchema, doc?: OpenApiDocument): string[] | undefined {
  const s = doc ? resolveSchema(schema, doc) : schema;
  if (Array.isArray(s.enum)) {
    const values = s.enum.filter((v) => v !== null);
    if (values.length > 0 && values.every((v) => typeof v === "string")) return values as string[];
  }
  if (typeof s.const === "string") return [s.const];
  const union = s.anyOf ?? s.oneOf;
  if (union && union.length > 0) {
    const out: string[] = [];
    for (const branch of union) {
      const b = doc ? resolveSchema(branch, doc) : branch;
      if (isNullSchema(b)) continue;
      const options = stringOptions(b, doc);
      if (!options) return undefined;
      out.push(...options);
    }
    return out.length > 0 ? [...new Set(out)] : undefined;
  }
  return undefined;
}

function isNullSchema(schema: JsonSchema): boolean {
  return schema.type === "null" || (Array.isArray(schema.type) && schema.type.length > 0 && schema.type.every((t) => t === "null"));
}

/** A union with a null branch (anyOf: [X, {type: "null"}]) unwrapped to X, with nullable set. */
function unwrapNullable(schema: JsonSchema, doc: OpenApiDocument | undefined): { schema: JsonSchema; nullable: boolean } {
  const resolved = doc ? resolveSchema(schema, doc) : schema;
  const union = resolved.anyOf ?? resolved.oneOf;
  if (union) {
    const rest = union.filter((b) => !isNullSchema(b));
    if (rest.length === 1 && rest.length < union.length) {
      const { anyOf: _a, oneOf: _o, ...siblings } = resolved;
      const inner = doc ? resolveSchema(rest[0], doc) : rest[0]!;
      return { schema: { ...inner, ...siblings }, nullable: true };
    }
  }
  return { schema: resolved, nullable: schemaTypes(resolved).nullable };
}

const MULTILINE_NAMES = /^(notes?|description|body|content|message|comment|summary|details|bio)$/i;

export function fieldFromSchema(name: string, raw: JsonSchema, required: boolean, doc?: OpenApiDocument, depth = 0): FieldSpec {
  const { schema, nullable } = unwrapNullable(raw, doc);
  const base: FieldBase = {
    name,
    label: schema.title ?? humanize(name),
    description: schema.description ?? raw.description,
    required,
    nullable,
  };
  const options = stringOptions(schema, doc);
  if (options) return { ...base, kind: "enum", options };

  const { types } = schemaTypes(schema);
  const type = types[0] ?? (schema.properties ? "object" : schema.items ? "array" : undefined);

  switch (type) {
    case "string":
      return {
        ...base,
        kind: "text",
        format: schema.format ?? (/password/i.test(name) ? "password" : undefined),
        minLength: schema.minLength,
        maxLength: schema.maxLength,
        pattern: schema.pattern,
        multiline: (schema.maxLength ?? 0) > 280 || MULTILINE_NAMES.test(name),
      };
    case "integer":
    case "number":
      return {
        ...base,
        kind: "number",
        integer: type === "integer",
        minimum: schema.minimum ?? (schema.exclusiveMinimum !== undefined ? schema.exclusiveMinimum + (type === "integer" ? 1 : 0) : undefined),
        maximum: schema.maximum ?? (schema.exclusiveMaximum !== undefined ? schema.exclusiveMaximum - (type === "integer" ? 1 : 0) : undefined),
      };
    case "boolean":
      return { ...base, kind: "boolean" };
    case "array": {
      const item = unwrapNullable(schema.items ?? {}, doc).schema;
      const itemOptions = stringOptions(item, doc);
      const itemType = schemaTypes(item).types[0] ?? (item.properties ? "object" : undefined);
      if (itemType === "string" || itemOptions) {
        return {
          ...base,
          kind: "string-list",
          minItems: schema.minItems,
          maxItems: schema.maxItems,
          item: { format: item.format, pattern: item.pattern, minLength: item.minLength, maxLength: item.maxLength, options: itemOptions },
        };
      }
      if (itemType === "object" && depth < 4) {
        return { ...base, kind: "object-list", fields: fieldsFromSchema(item, doc, depth + 1), minItems: schema.minItems, maxItems: schema.maxItems };
      }
      return { ...base, kind: "json" };
    }
    case "object":
      if (schema.properties && depth < 4) return { ...base, kind: "object", fields: fieldsFromSchema(schema, doc, depth + 1) };
      return { ...base, kind: "json" };
    default:
      return { ...base, kind: "json" };
  }
}

/**
 * The fields of an object schema, skipping readOnly properties. Required
 * fields come first, otherwise property order is kept: generated documents
 * often list properties alphabetically, and a form should lead with what it
 * needs.
 */
export function fieldsFromSchema(schema: JsonSchema | undefined, doc?: OpenApiDocument, depth = 0): FieldSpec[] {
  if (!schema) return [];
  const s = doc ? resolveSchema(schema, doc) : schema;
  const required = new Set(s.required ?? []);
  const fields = Object.entries(s.properties ?? {})
    .filter(([, prop]) => !(doc ? resolveSchema(prop, doc) : prop).readOnly)
    .map(([name, prop]) => fieldFromSchema(name, prop, required.has(name), doc, depth));
  return [...fields.filter((f) => f.required), ...fields.filter((f) => !f.required)];
}

/* ---------- Values ---------- */

/** "2026-12-20T09:30:00Z" → the "2026-12-20T10:30" a datetime-local input shows, in local time. */
export function isoToLocalInput(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function emptyValue(field: FieldSpec): FieldValue {
  switch (field.kind) {
    case "boolean":
      return false;
    case "string-list":
      return [];
    case "object":
      return initialValues(field.fields);
    case "object-list":
      // A required list with minItems starts with that many rows, so the form shows what's expected.
      return Array.from({ length: Math.max(field.minItems ?? 0, field.required ? 1 : 0) }, () => initialValues(field.fields));
    case "enum":
      return field.required && field.options.length === 1 ? field.options[0]! : "";
    default:
      return "";
  }
}

/** Form values for a list of fields, optionally filled from an existing object (for edit forms). */
export function initialValues(fields: FieldSpec[], from?: Record<string, unknown> | null): FormValues {
  const out: FormValues = {};
  for (const field of fields) {
    const existing = from?.[field.name];
    out[field.name] = existing === undefined || existing === null ? emptyValue(field) : valueFrom(field, existing);
  }
  return out;
}

function valueFrom(field: FieldSpec, value: unknown): FieldValue {
  switch (field.kind) {
    case "text":
      if (typeof value !== "string") return String(value);
      return field.format === "date-time" ? isoToLocalInput(value) : value;
    case "number":
      return typeof value === "number" ? String(value) : String(value ?? "");
    case "boolean":
      return Boolean(value);
    case "enum":
      return typeof value === "string" ? value : "";
    case "string-list":
      return Array.isArray(value) ? value.map(String) : [];
    case "object":
      return initialValues(field.fields, value as Record<string, unknown>);
    case "object-list":
      return Array.isArray(value) ? value.map((v) => initialValues(field.fields, v as Record<string, unknown>)) : [];
    case "json":
      return JSON.stringify(value, null, 2);
  }
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** Problems with the values, keyed by dotted path ("policies.0.resources"). Empty when valid. */
export function validateValues(fields: FieldSpec[], values: FormValues, prefix = ""): Record<string, string> {
  const errors: Record<string, string> = {};
  for (const field of fields) {
    const path = prefix ? `${prefix}.${field.name}` : field.name;
    const message = validateField(field, values[field.name], path, errors);
    if (message) errors[path] = message;
  }
  return errors;
}

function validateField(field: FieldSpec, value: FieldValue | undefined, path: string, errors: Record<string, string>): string | undefined {
  switch (field.kind) {
    case "text": {
      const text = typeof value === "string" ? value : "";
      if (text === "") return field.required ? `${field.label} is required.` : undefined;
      if (field.minLength !== undefined && [...text].length < field.minLength) {
        return field.minLength === 1 ? `${field.label} is required.` : `Use at least ${field.minLength} characters.`;
      }
      if (field.maxLength !== undefined && [...text].length > field.maxLength) return `Use at most ${field.maxLength} characters.`;
      if (field.format === "email" && !EMAIL.test(text)) return "Enter a valid email address.";
      if (field.format === "date-time" && Number.isNaN(new Date(text).getTime())) return "Enter a valid date and time.";
      if (field.format === "uri" || field.format === "url") {
        try {
          new URL(text);
        } catch {
          return "Enter a valid URL.";
        }
      }
      if (field.pattern && !safeRegExp(field.pattern)?.test(text)) return `${field.label} isn't in the expected format.`;
      return undefined;
    }
    case "number": {
      const text = typeof value === "string" ? value.trim() : "";
      if (text === "") return field.required ? `${field.label} is required.` : undefined;
      const n = Number(text);
      if (!Number.isFinite(n)) return "Enter a number.";
      if (field.integer && !Number.isInteger(n)) return "Enter a whole number.";
      if (field.minimum !== undefined && n < field.minimum) return `Must be at least ${field.minimum}.`;
      if (field.maximum !== undefined && n > field.maximum) return `Must be at most ${field.maximum}.`;
      return undefined;
    }
    case "boolean":
      return undefined;
    case "enum": {
      const text = typeof value === "string" ? value : "";
      if (text === "") return field.required ? `Choose a ${field.label.toLowerCase()}.` : undefined;
      return field.options.includes(text) ? undefined : "Choose one of the options.";
    }
    case "string-list": {
      const list = Array.isArray(value) ? (value as string[]) : [];
      const min = field.minItems ?? 0;
      if (list.length < min) return min === 1 ? "Add at least one." : `Add at least ${min}.`;
      if (field.maxItems !== undefined && list.length > field.maxItems) return `Use at most ${field.maxItems}.`;
      const { item } = field;
      for (const entry of list) {
        if (item.options && !item.options.includes(entry)) return `"${entry}" isn't one of the options.`;
        if (item.format === "email" && !EMAIL.test(entry)) return `"${entry}" isn't a valid email address.`;
        if (item.minLength !== undefined && entry.length < item.minLength) return `Each entry needs at least ${item.minLength} characters.`;
        if (item.maxLength !== undefined && entry.length > item.maxLength) return `Each entry can have at most ${item.maxLength} characters.`;
        if (item.pattern && !safeRegExp(item.pattern)?.test(entry)) return `"${entry}" isn't in the expected format.`;
      }
      return undefined;
    }
    case "object": {
      Object.assign(errors, validateValues(field.fields, (value as FormValues) ?? {}, path));
      return undefined;
    }
    case "object-list": {
      const rows = Array.isArray(value) ? (value as FormValues[]) : [];
      const min = field.minItems ?? 0;
      if (rows.length < min) return min === 1 ? `Add at least one ${singular(field.label).toLowerCase()}.` : `Add at least ${min}.`;
      if (field.maxItems !== undefined && rows.length > field.maxItems) return `Use at most ${field.maxItems}.`;
      rows.forEach((row, i) => Object.assign(errors, validateValues(field.fields, row, `${path}.${i}`)));
      return undefined;
    }
    case "json": {
      const text = typeof value === "string" ? value.trim() : "";
      if (text === "") return field.required ? `${field.label} is required.` : undefined;
      try {
        JSON.parse(text);
        return undefined;
      } catch {
        return "Enter valid JSON.";
      }
    }
  }
}

function safeRegExp(pattern: string): RegExp | undefined {
  try {
    return new RegExp(pattern, "u");
  } catch {
    return undefined;
  }
}

/** "Policies" → "Policy", "Tokens" → "Token". Good enough for labels. */
export function singular(word: string): string {
  if (/ies$/i.test(word)) return word.slice(0, -3) + "y";
  if (/(ss|us)$/i.test(word)) return word;
  if (/(x|ch|sh|ses)$/i.test(word)) return word.replace(/es$/i, "");
  return word.replace(/s$/i, "");
}

/**
 * The request body for valid values. Empty optional fields are left out
 * (or sent as null when `nulls` is set, which PATCH uses to clear a value).
 */
export function toPayload(fields: FieldSpec[], values: FormValues, options: { nulls?: boolean } = {}): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const field of fields) {
    const value = convert(field, values[field.name], options);
    if (value === undefined) {
      if (options.nulls && field.nullable) out[field.name] = null;
      continue;
    }
    out[field.name] = value;
  }
  return out;
}

function convert(field: FieldSpec, value: FieldValue | undefined, options: { nulls?: boolean }): unknown {
  switch (field.kind) {
    case "text": {
      const text = typeof value === "string" ? value : "";
      if (text === "" && !field.required) return undefined;
      if (field.format === "date-time" && text) return new Date(text).toISOString();
      return text;
    }
    case "number": {
      const text = typeof value === "string" ? value.trim() : "";
      return text === "" ? undefined : Number(text);
    }
    case "boolean":
      return Boolean(value);
    case "enum": {
      const text = typeof value === "string" ? value : "";
      return text === "" ? undefined : text;
    }
    case "string-list": {
      const list = Array.isArray(value) ? (value as string[]) : [];
      return list.length === 0 && !field.required ? undefined : list;
    }
    case "object": {
      const obj = toPayload(field.fields, (value as FormValues) ?? {}, options);
      return Object.keys(obj).length === 0 && !field.required ? undefined : obj;
    }
    case "object-list": {
      const rows = Array.isArray(value) ? (value as FormValues[]) : [];
      if (rows.length === 0 && !field.required) return undefined;
      return rows.map((row) => toPayload(field.fields, row, options));
    }
    case "json": {
      const text = typeof value === "string" ? value.trim() : "";
      return text === "" ? undefined : JSON.parse(text);
    }
  }
}

/* ---------- Table columns ---------- */

export type ColumnKind = "text" | "date" | "boolean" | "number" | "list" | "count" | "enum" | "code";

export interface Column {
  key: string;
  label: string;
  kind: ColumnKind;
}

const NAME_KEYS = ["name", "title", "label", "display_name", "email"];

/** Table columns for a list item schema: scalars and short lists, the name first, at most `max`. */
export function columnsFromSchema(schema: JsonSchema | undefined, doc?: OpenApiDocument, max = 6): Column[] {
  if (!schema) return [];
  const s = doc ? resolveSchema(schema, doc) : schema;
  const columns: Column[] = [];
  for (const [key, raw] of Object.entries(s.properties ?? {})) {
    const { schema: prop } = unwrapNullable(raw, doc);
    const { types } = schemaTypes(prop);
    const type = types[0] ?? (prop.properties ? "object" : prop.items ? "array" : undefined);
    let kind: ColumnKind | undefined;
    if (stringOptions(prop, doc)) kind = "enum";
    else if (type === "string") kind = prop.format === "date-time" || prop.format === "date" ? "date" : key === "id" || key.endsWith("_id") || key === "prefix" ? "code" : "text";
    else if (type === "boolean") kind = "boolean";
    else if (type === "number" || type === "integer") kind = "number";
    else if (type === "array") {
      const item = unwrapNullable(prop.items ?? {}, doc).schema;
      kind = schemaTypes(item).types[0] === "string" ? "list" : "count";
    }
    if (kind) columns.push({ key, label: humanize(key), kind });
  }
  columns.sort((a, b) => rank(a) - rank(b));
  return columns.slice(0, max);
}

function rank(column: Column): number {
  const named = NAME_KEYS.indexOf(column.key);
  if (named >= 0) return named;
  if (column.key === "id") return 90;
  return 10;
}
