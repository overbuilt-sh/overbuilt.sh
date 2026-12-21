/**
 * How often one browser may ask to join, kept in localStorage. It stops a
 * double click or an impatient retry loop from hammering the API; the server
 * filters out duplicate addresses either way.
 */

export const MAX_ATTEMPTS = 3;
export const WINDOW_MS = 10 * 60 * 1000;
const KEY = "overbuilt-early-access";

export type Record = { attempts: number[]; joined?: string };

/** Storage that may be missing or throw (private mode, disabled storage). */
export type Store = Pick<Storage, "getItem" | "setItem">;

export function load(store: Store | undefined): Record {
  try {
    const raw = store?.getItem(KEY);
    if (!raw) return { attempts: [] };
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return { attempts: [] };
    const { attempts, joined } = parsed as { attempts?: unknown; joined?: unknown };
    return {
      attempts: Array.isArray(attempts) ? attempts.filter((t): t is number => typeof t === "number") : [],
      joined: typeof joined === "string" ? joined : undefined,
    };
  } catch {
    return { attempts: [] };
  }
}

export function save(store: Store | undefined, record: Record) {
  try {
    store?.setItem(KEY, JSON.stringify(record));
  } catch {
    // Storage is full or off: the limit lasts as long as the page does.
  }
}

/** Attempts still inside the window. */
function recent(record: Record, now: number): number[] {
  return record.attempts.filter((t) => now - t < WINDOW_MS && t <= now);
}

/** Milliseconds until another attempt is allowed; 0 if one is allowed now. */
export function waitFor(record: Record, now: number): number {
  const attempts = recent(record, now);
  if (attempts.length < MAX_ATTEMPTS) return 0;
  const oldest = Math.min(...attempts);
  return oldest + WINDOW_MS - now;
}

export function withAttempt(record: Record, now: number): Record {
  return { ...record, attempts: [...recent(record, now), now] };
}

export function withJoined(record: Record, email: string): Record {
  return { ...record, joined: email };
}

/** "a minute", "4 minutes": how long to wait, rounded up. */
export function describeWait(ms: number): string {
  const minutes = Math.max(1, Math.ceil(ms / 60000));
  return minutes === 1 ? "a minute" : `${minutes} minutes`;
}
