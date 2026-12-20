import { describe, expect, it } from "vitest";
import { appHref, overbuiltApps } from "./apps";

describe("apps", () => {
  it("lists accounts and tasks with origins and no trailing slash", () => {
    const apps = overbuiltApps();
    expect(apps.map((a) => a.id)).toEqual(["accounts", "tasks"]);
    for (const app of apps) expect(app.url).not.toMatch(/\/$/);
  });

  it("links within an app by path and across apps by URL", () => {
    expect(appHref("accounts", "accounts", "/profile")).toBe("/profile");
    expect(appHref("tasks", "accounts", "/profile")).toMatch(/^https?:\/\/[^/]+\/profile$/);
  });
});
