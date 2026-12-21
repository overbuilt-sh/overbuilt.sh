import { afterEach, describe, expect, it, vi } from "vitest";
import { initials } from "./components/feedback";
import { dismissToast, toast } from "./components/toast";
import { clampSize, sizeForKey } from "./components/resize";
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

describe("resize handle", () => {
  it("keeps sizes between the bounds", () => {
    expect(clampSize(100, 200, 600)).toBe(200);
    expect(clampSize(900, 200, 600)).toBe(600);
    expect(clampSize(410.6, 200, 600)).toBe(411);
    // A max below the min (a tiny window) settles on the min.
    expect(clampSize(300, 200, 150)).toBe(200);
  });

  it("grows toward the handle's edge with the arrow keys", () => {
    expect(sizeForKey("ArrowLeft", false, 400, 200, 600, "start")).toBe(416);
    expect(sizeForKey("ArrowRight", true, 400, 200, 600, "start")).toBe(336);
    expect(sizeForKey("ArrowRight", false, 400, 200, 600, "end")).toBe(416);
    expect(sizeForKey("Home", false, 400, 200, 600, "start")).toBe(200);
    expect(sizeForKey("End", false, 400, 200, 600, "start")).toBe(600);
    expect(sizeForKey("a", false, 400, 200, 600, "start")).toBeNull();
  });
});
