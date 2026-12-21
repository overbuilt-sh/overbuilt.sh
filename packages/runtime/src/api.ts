import { runtimeConfig } from "./config";

/*
 * Every request to an Overbuilt API goes through here: the base URL comes from
 * VITE_API_URL, and cookies are always sent (`credentials: "include"`), which
 * is what lets the ob_session cookie on .overbuilt.sh reach api.overbuilt.sh
 * from sso.overbuilt.sh, tasks.overbuilt.sh and so on.
 */

/** fetch with credentials included; generated clients get this as their `fetch`. */
export const apiFetch: typeof fetch = (input, init) => fetch(input, { ...init, credentials: "include" });

const unauthorizedListeners = new Set<() => void>();

/** Called whenever any API answers 401; the session provider uses it to notice a revoked or expired session. */
export function onUnauthorized(listener: () => void): () => void {
  unauthorizedListeners.add(listener);
  return () => unauthorizedListeners.delete(listener);
}

function notifyUnauthorized() {
  for (const l of unauthorizedListeners) l();
}

/** The options every onekit-generated client accepts that the runtime fills in. */
export interface ApiClientOptions {
  fetch: typeof fetch;
  onUnauthorized: (res: Response) => void;
}

export type ApiClientConstructor<C> = new (baseUrl: string, options: ApiClientOptions) => C;

/**
 * Builds a generated client (AccountsClient, TokensClient, ...) against the
 * configured API origin with credentials included. Create clients with this,
 * never with `new` directly.
 *
 *   const tokens = createClient(TokensClient);
 *   await tokens.listTokens({});
 */
export function createClient<C>(Client: ApiClientConstructor<C>, options: { baseUrl?: string } = {}): C {
  return new Client(options.baseUrl ?? runtimeConfig().apiUrl, {
    fetch: apiFetch,
    onUnauthorized: notifyUnauthorized,
  });
}

/** An error response from apiRequest. Has the same shape as the generated ApiError. */
export class HttpError extends Error {
  readonly statusCode: number;
  readonly body: unknown;

  constructor(statusCode: number, message: string, body: unknown) {
    super(message);
    this.name = "HttpError";
    this.statusCode = statusCode;
    this.body = body;
  }
}

export interface ApiRequest {
  method: string;
  /** Full API path, such as /identity/v1/tokens. */
  path: string;
  query?: Record<string, string | number | boolean | undefined | null>;
  /** Sent as JSON, or as is for a Blob or File (an upload), with its type. */
  body?: unknown;
  signal?: AbortSignal;
}

/**
 * An untyped JSON request, for code that works from schemas rather than
 * generated clients (the schema-driven features). Throws HttpError with the
 * server's {message} on a non-2xx status.
 */
export async function apiRequest<T = unknown>({ method, path, query, body, signal }: ApiRequest): Promise<T> {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value !== undefined && value !== null && value !== "") params.set(key, String(value));
  }
  const qs = params.toString();
  const init: RequestInit = { method, headers: { Accept: "application/json" } };
  if (signal) init.signal = signal;
  if (body instanceof Blob) {
    init.body = body;
    init.headers = { ...init.headers, "Content-Type": body.type || "application/octet-stream" };
  } else if (body !== undefined) {
    init.body = JSON.stringify(body);
    init.headers = { ...init.headers, "Content-Type": "application/json" };
  }
  const res = await apiFetch(`${runtimeConfig().apiUrl}${path}${qs ? `?${qs}` : ""}`, init);
  const text = await res.text();
  let json: unknown = undefined;
  try {
    json = text ? JSON.parse(text) : undefined;
  } catch {
    json = text;
  }
  if (!res.ok) {
    if (res.status === 401) notifyUnauthorized();
    const message =
      json && typeof json === "object" && "message" in json && typeof json.message === "string" ? json.message : `Request failed (${res.status})`;
    throw new HttpError(res.status, message, json);
  }
  return json as T;
}

/** The HTTP status of an error from a generated client or apiRequest, if it has one. */
export function errorStatus(error: unknown): number | undefined {
  if (error && typeof error === "object" && "statusCode" in error && typeof error.statusCode === "number") return error.statusCode;
  return undefined;
}

/** A sentence to show a person for any error a request can throw. */
export function errorMessage(error: unknown, fallback = "Something went wrong. Please try again."): string {
  if (!error) return fallback;
  if (error instanceof DOMException && (error.name === "AbortError" || error.name === "TimeoutError")) {
    return "The request timed out. Check your connection and try again.";
  }
  if (error instanceof TypeError && /fetch|network|load failed/i.test(error.message)) {
    return "Couldn't reach the server. Check your connection and try again.";
  }
  // Generated clients validate requests before sending them.
  if (error instanceof Error && error.name === "RequestValidationError" && "violations" in error && Array.isArray(error.violations)) {
    return `Please check the form: ${(error.violations as string[]).join("; ")}.`;
  }
  const status = errorStatus(error);
  if (status !== undefined && status >= 500) return "The server had a problem. Please try again in a moment.";
  if (error instanceof Error && error.message && !/^unexpected status/.test(error.message)) {
    const msg = error.message.trim();
    return msg.charAt(0).toUpperCase() + msg.slice(1);
  }
  return fallback;
}
