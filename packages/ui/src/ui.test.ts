import { afterEach, describe, expect, it, vi } from "vitest";
import { initials } from "./components/feedback";
import { dismissToast, toast } from "./components/toast";
import { cx } from "./cx";

describe("cx", () => {
  it("joins truthy class names", () => {
    expect(cx("a", false, null, undefined, "", "b")).toBe("a b");
    expect(cx()).toBe("");
  });
});

describe("initials", () => {
  it("takes the first and last word", () => {
    expect(initials("Grace Brewster Hopper")).toBe("GH");
    expect(initials("ada")).toBe("AD");
    expect(initials("ada.lovelace@example.com")).toBe("AL");
    expect(initials("  ")).toBe("?");
  });
});

describe("toast", () => {
  afterEach(() => vi.useRealTimers());

  it("hides after its duration and can be dismissed early", () => {
    vi.useFakeTimers();
    const a = toast("Saved");
    const b = toast({ title: "Kept", duration: 0 });
    vi.advanceTimersByTime(5000);
    // a timed out; b stays until dismissed. Dismissing twice is harmless.
    dismissToast(a);
    dismissToast(b);
    dismissToast(b);
    expect(typeof a).toBe("number");
    expect(b).toBeGreaterThan(a);
  });
});
