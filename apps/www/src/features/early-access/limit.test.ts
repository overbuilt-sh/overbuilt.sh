import { describe, expect, it } from "vitest";
import { MAX_ATTEMPTS, WINDOW_MS, describeWait, load, save, waitFor, withAttempt, withJoined, type Store } from "./limit";

function memory(): Store {
  const data = new Map<string, string>();
  return { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
}

describe("early access limit", () => {
  it("allows a few attempts, then asks to wait until the oldest ages out", () => {
    let record = load(memory());
    const start = 1_000_000;
    for (let i = 0; i < MAX_ATTEMPTS; i++) {
      expect(waitFor(record, start + i)).toBe(0);
      record = withAttempt(record, start + i);
    }
    expect(waitFor(record, start + MAX_ATTEMPTS)).toBe(WINDOW_MS - MAX_ATTEMPTS);
    expect(waitFor(record, start + WINDOW_MS)).toBe(0);
  });

  it("survives a reload", () => {
    const store = memory();
    save(store, withJoined(withAttempt({ attempts: [] }, 5), "ada@example.com"));
    expect(load(store)).toEqual({ attempts: [5], joined: "ada@example.com" });
  });

  it("treats junk or missing storage as a clean slate", () => {
    const junk: Store = { getItem: () => "{nope", setItem: () => undefined };
    const broken: Store = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
    };
    expect(load(junk)).toEqual({ attempts: [] });
    expect(load(broken)).toEqual({ attempts: [] });
    expect(load(undefined)).toEqual({ attempts: [] });
    expect(() => save(broken, { attempts: [] })).not.toThrow();
  });

  it("rounds waits up to whole minutes", () => {
    expect(describeWait(1)).toBe("a minute");
    expect(describeWait(60_001)).toBe("2 minutes");
  });
});
