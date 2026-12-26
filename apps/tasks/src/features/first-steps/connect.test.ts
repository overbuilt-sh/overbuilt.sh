import { describe, expect, it } from "vitest";
import { CONNECT_APPS } from "./connect";

const URL_ = "https://api.example.com/tasks/v1/mcp";
const app = (id: string) => CONNECT_APPS.find((a) => a.id === id)!;

describe("connecting an app", () => {
  it("gives every app something to do", () => {
    for (const a of CONNECT_APPS) expect(Boolean(a.command || a.link || a.address), a.id).toBe(true);
  });

  it("puts the address in every command", () => {
    for (const a of CONNECT_APPS) if (a.command) expect(a.command(URL_).split(" "), a.id).toContain(URL_);
  });

  it("makes install links the editors can read back", () => {
    const cursor = new URL(app("cursor").link!.href(URL_));
    expect(cursor.searchParams.get("name")).toBe("overbuilt");
    expect(JSON.parse(atob(cursor.searchParams.get("config")!))).toEqual({ url: URL_ });
    const vscode = app("vscode").link!.href(URL_);
    expect(JSON.parse(decodeURIComponent(vscode.slice(vscode.indexOf("?") + 1)))).toEqual({ name: "overbuilt", type: "http", url: URL_ });
  });
});
