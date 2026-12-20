import { describe, expect, it } from "vitest";
import { appHref, overbuiltApps } from "./apps";

describe("apps", () => {
  it("lists sso and tasks with origins and no trailing slash", () => {
    const apps = overbuiltApps();
    expect(apps.map((a) => a.id)).toEqual(["sso", "tasks"]);
    for (const app of apps) expect(app.url).not.toMatch(/\/$/);
  });

  it("links within an app by path and across apps by URL", () => {
    expect(appHref("sso", "sso", "/profile")).toBe("/profile");
    expect(appHref("tasks", "sso", "/profile")).toMatch(/^https?:\/\/[^/]+\/profile$/);
  });
});
