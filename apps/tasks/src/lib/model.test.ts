import { describe, expect, it } from "vitest";
import { nextColor } from "./model";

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
