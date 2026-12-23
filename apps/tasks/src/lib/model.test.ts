import { describe, expect, it } from "vitest";
import { claimHolder, claimMinutesLeft, formatMinutes, nextColor, project } from "./model";

describe("nextColor", () => {
  it("picks a color nobody uses yet", () => {
    expect(nextColor([])).toBe("red");
    expect(nextColor(["red", "orange"])).toBe("amber");
  });

  it("falls back to the least used once every color is taken", () => {
    const all = ["red", "orange", "amber", "green", "teal", "blue", "indigo", "violet", "pink", "gray"] as const;
    expect(nextColor([...all, "red"])).toBe("orange");
  });
});

describe("project colors", () => {
  it("keeps palette names and custom hex colors, and falls back to gray", () => {
    expect(project({ color: "teal" }).color).toBe("teal");
    expect(project({ color: "#3B82F6" }).color).toBe("#3b82f6");
    expect(project({ color: "#fff" }).color).toBe("gray");
    expect(project({ color: "purple" }).color).toBe("gray");
  });

  it("ignores custom colors when suggesting the next one", () => {
    expect(nextColor(["#123456"])).toBe("red");
  });
});

describe("claims", () => {
  it("say whose app it is", () => {
    const claim = (name: string) => ({ app: "opencode", person: { id: "sam", name, email: "" } });
    expect(claimHolder(claim("Sam Rivera"), "sam")).toBe("Your opencode");
    expect(claimHolder(claim("Sam Rivera"), "maya")).toBe("Sam's opencode");
    expect(claimHolder(claim("sam@example.com"), "maya")).toBe("sam's opencode");
  });

  it("count down to nothing, in minutes and hours", () => {
    const now = Date.parse("2026-12-22T12:00:00Z");
    expect(claimMinutesLeft({ expiresAt: "2026-12-22T12:14:01Z" }, now)).toBe(15);
    expect(claimMinutesLeft({ expiresAt: "2026-12-22T11:59:00Z" }, now)).toBe(0);
    expect(claimMinutesLeft({ expiresAt: null }, now)).toBeNull();
    expect([1, 60, 65, 360].map(formatMinutes)).toEqual(["1 min", "1 hr", "1 hr 5 min", "6 hr"]);
  });
});
