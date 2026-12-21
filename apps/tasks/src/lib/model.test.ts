import { describe, expect, it } from "vitest";
import { nextColor, project } from "./model";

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
