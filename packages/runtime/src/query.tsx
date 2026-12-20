import { createContext, useCallback, useContext, useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";

/*
 * Small data hooks. Queries are cached by key (an array, compared as JSON);
 * concurrent requests for a key share one promise; invalidating a key prefix
 * marks every matching entry stale and refetches the ones on screen.
 */

export type QueryKey = readonly unknown[];

export type QueryStatus = "pending" | "success" | "error";

export interface QueryState<T> {
  status: QueryStatus;
  data: T | undefined;
  error: unknown;
  /** A request is in flight (the first load or a background refetch). */
  isFetching: boolean;
  updatedAt: number;
}

interface Entry {
  key: QueryKey;
  hash: string;
  state: QueryState<unknown>;
  promise: Promise<unknown> | undefined;
  fn: (() => Promise<unknown>) | undefined;
  stale: boolean;
  listeners: Set<() => void>;
  /** Bumps on every new fetch, so a slow stale response can't overwrite a newer one. */
  generation: number;
}

export function hashKey(key: QueryKey): string {
  return JSON.stringify(key, (_, value: unknown) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value as Record<string, unknown>).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : value,
  );
}

/** Whether `key` starts with `prefix`, element by element. */
export function keyStartsWith(key: QueryKey, prefix: QueryKey): boolean {
  if (prefix.length > key.length) return false;
  return prefix.every((part, i) => hashKey([part]) === hashKey([key[i]]));
}

const initialState: QueryState<unknown> = { status: "pending", data: undefined, error: undefined, isFetching: false, updatedAt: 0 };

export class QueryClient {
  private entries = new Map<string, Entry>();

  private entry(key: QueryKey): Entry {
    const hash = hashKey(key);
    let entry = this.entries.get(hash);
    if (!entry) {
      entry = { key, hash, state: initialState, promise: undefined, fn: undefined, stale: true, listeners: new Set(), generation: 0 };
      this.entries.set(hash, entry);
    }
    return entry;
  }

  private set(entry: Entry, patch: Partial<QueryState<unknown>>) {
    entry.state = { ...entry.state, ...patch };
    for (const l of entry.listeners) l();
  }

  getState<T>(key: QueryKey): QueryState<T> {
    return this.entry(key).state as QueryState<T>;
  }

  subscribe(key: QueryKey, listener: () => void): () => void {
    const entry = this.entry(key);
    entry.listeners.add(listener);
    return () => entry.listeners.delete(listener);
  }

  /** Fetches a key unless fresh data or a request for it already exists. */
  fetch<T>(key: QueryKey, fn: () => Promise<T>, options: { staleTime?: number; force?: boolean } = {}): Promise<T> {
    const entry = this.entry(key);
    entry.fn = fn;
    const fresh = entry.state.status === "success" && !entry.stale && Date.now() - entry.state.updatedAt < (options.staleTime ?? 0);
    if (!options.force && fresh) return Promise.resolve(entry.state.data as T);
    if (entry.promise && !options.force) return entry.promise as Promise<T>;
    const generation = ++entry.generation;
    this.set(entry, { isFetching: true });
    const promise = fn().then(
      (data) => {
        if (entry.generation === generation) {
          entry.stale = false;
          entry.promise = undefined;
          this.set(entry, { status: "success", data, error: undefined, isFetching: false, updatedAt: Date.now() });
        }
        return data;
      },
      (error: unknown) => {
        if (entry.generation === generation) {
          entry.promise = undefined;
          // Keep showing old data on a failed refetch; only the first load becomes an error.
          this.set(entry, { status: entry.state.data === undefined ? "error" : entry.state.status, error, isFetching: false });
        }
        throw error;
      },
    );
    entry.promise = promise;
    return promise;
  }

  /** Writes data for a key directly, e.g. the result of a mutation. */
  setData<T>(key: QueryKey, data: T | ((old: T | undefined) => T)) {
    const entry = this.entry(key);
    const next = typeof data === "function" ? (data as (old: T | undefined) => T)(entry.state.data as T | undefined) : data;
    entry.generation++;
    entry.promise = undefined;
    entry.stale = false;
    this.set(entry, { status: "success", data: next, error: undefined, isFetching: false, updatedAt: Date.now() });
  }

  getData<T>(key: QueryKey): T | undefined {
    return this.entries.get(hashKey(key))?.state.data as T | undefined;
  }

  /** Marks every key starting with `prefix` stale and refetches those being watched. */
  invalidate(prefix: QueryKey = []): Promise<void> {
    const jobs: Promise<unknown>[] = [];
    for (const entry of this.entries.values()) {
      if (!keyStartsWith(entry.key, prefix)) continue;
      entry.stale = true;
      if (entry.listeners.size > 0 && entry.fn) jobs.push(this.fetch(entry.key, entry.fn, { force: true }).catch(() => undefined));
    }
    return Promise.all(jobs).then(() => undefined);
  }

  /** Drops cached data, e.g. on sign-out, so one account's data never shows for another. */
  clear(prefix: QueryKey = []) {
    for (const [hash, entry] of this.entries) {
      if (!keyStartsWith(entry.key, prefix)) continue;
      entry.generation++;
      entry.promise = undefined;
      entry.stale = true;
      if (entry.listeners.size === 0) this.entries.delete(hash);
      else this.set(entry, initialState);
    }
  }

  /** Refetches every watched entry that is stale or older than staleTime (used on window focus). */
  refetchWatched(staleTime: number) {
    for (const entry of this.entries.values()) {
      if (entry.listeners.size === 0 || !entry.fn) continue;
      if (entry.stale || Date.now() - entry.state.updatedAt >= staleTime) {
        this.fetch(entry.key, entry.fn, { force: true }).catch(() => undefined);
      }
    }
  }
}

const QueryClientContext = createContext<QueryClient | null>(null);

export function QueryClientProvider({ client, children, refetchOnFocusAfter = 30_000 }: { client: QueryClient; children: ReactNode; refetchOnFocusAfter?: number }) {
  useEffect(() => {
    const onFocus = () => {
      if (document.visibilityState === "visible") client.refetchWatched(refetchOnFocusAfter);
    };
    document.addEventListener("visibilitychange", onFocus);
    return () => document.removeEventListener("visibilitychange", onFocus);
  }, [client, refetchOnFocusAfter]);
  return <QueryClientContext.Provider value={client}>{children}</QueryClientContext.Provider>;
}

export function useQueryClient(): QueryClient {
  const client = useContext(QueryClientContext);
  if (!client) throw new Error("useQueryClient needs a <QueryClientProvider> (createApp adds one)");
  return client;
}

export interface UseQueryOptions {
  /** Skip fetching while false (e.g. until an id is known). */
  enabled?: boolean;
  /** How long data stays fresh before a remount refetches it. Default 10s. */
  staleTime?: number;
}

export interface UseQueryResult<T> extends QueryState<T> {
  /** No data yet and a first request is running. */
  isLoading: boolean;
  isError: boolean;
  isSuccess: boolean;
  refetch: () => Promise<T | undefined>;
}

export function useQuery<T>(key: QueryKey, fn: () => Promise<T>, options: UseQueryOptions = {}): UseQueryResult<T> {
  const client = useQueryClient();
  const { enabled = true, staleTime = 10_000 } = options;
  const hash = hashKey(key);
  const fnRef = useRef(fn);
  fnRef.current = fn;
  // Key and hash change together; holding the key in a ref keeps callbacks stable per hash.
  const keyRef = useRef(key);
  keyRef.current = key;

  const subscribe = useCallback((listener: () => void) => client.subscribe(keyRef.current, listener), [client, hash]);
  const getSnapshot = useCallback(() => client.getState<T>(keyRef.current), [client, hash]);
  const state = useSyncExternalStore(subscribe, getSnapshot, getSnapshot);

  useEffect(() => {
    if (!enabled) return;
    client.fetch(keyRef.current, () => fnRef.current(), { staleTime }).catch(() => undefined);
  }, [client, hash, enabled, staleTime]);

  const refetch = useCallback(
    () => client.fetch(keyRef.current, () => fnRef.current(), { force: true }).catch(() => undefined),
    [client, hash],
  );

  return {
    ...state,
    isLoading: enabled && state.status === "pending",
    isError: state.status === "error",
    isSuccess: state.status === "success",
    refetch,
  };
}

export interface UseMutationOptions<TVars, TData> {
  onSuccess?: (data: TData, vars: TVars) => unknown;
  onError?: (error: unknown, vars: TVars) => unknown;
  /** Query key prefixes to invalidate after success. */
  invalidates?: QueryKey[];
}

export interface UseMutationResult<TVars, TData> {
  /** Runs the mutation; errors go to `error` and onError instead of throwing. */
  mutate: (vars: TVars) => void;
  /** Runs the mutation and returns its promise, which rejects on error. */
  mutateAsync: (vars: TVars) => Promise<TData>;
  isPending: boolean;
  error: unknown;
  data: TData | undefined;
  reset: () => void;
}

export function useMutation<TVars = void, TData = unknown>(
  fn: (vars: TVars) => Promise<TData>,
  options: UseMutationOptions<TVars, TData> = {},
): UseMutationResult<TVars, TData> {
  const client = useQueryClient();
  const [state, setState] = useState<{ isPending: boolean; error: unknown; data: TData | undefined }>({
    isPending: false,
    error: undefined,
    data: undefined,
  });
  const latest = useRef({ fn, options });
  latest.current = { fn, options };
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const mutateAsync = useCallback(
    async (vars: TVars) => {
      const { fn: run, options: opts } = latest.current;
      setState({ isPending: true, error: undefined, data: undefined });
      try {
        const data = await run(vars);
        await Promise.all((opts.invalidates ?? []).map((k) => client.invalidate(k)));
        await opts.onSuccess?.(data, vars);
        if (mounted.current) setState({ isPending: false, error: undefined, data });
        return data;
      } catch (error) {
        if (mounted.current) setState({ isPending: false, error, data: undefined });
        await opts.onError?.(error, vars);
        throw error;
      }
    },
    [client],
  );

  const mutate = useCallback((vars: TVars) => void mutateAsync(vars).catch(() => undefined), [mutateAsync]);
  const reset = useCallback(() => setState({ isPending: false, error: undefined, data: undefined }), []);

  return { ...state, mutate, mutateAsync, reset };
}
