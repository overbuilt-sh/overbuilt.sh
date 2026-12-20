import { describe, expect, it, vi } from "vitest";
import { buildNav, guard } from "./app";
import { defineFeature } from "./feature";
import { QueryClient, hashKey, keyStartsWith } from "./query";
import { isAllowedReturnTo } from "./return-to";
import { buildPath, findRoute, matchPath } from "./router";

describe("router", () => {
  it("matches static paths, params and a rest wildcard", () => {
    expect(matchPath("/tokens", "/tokens")).toEqual({});
    expect(matchPath("/tokens", "/tokens/")).toEqual({});
    expect(matchPath("/tokens/:id", "/tokens/t%201")).toEqual({ id: "t 1" });
    expect(matchPath("/tokens/:id", "/tokens")).toBeNull();
    expect(matchPath("/tokens", "/tokens/new")).toBeNull();
    expect(matchPath("/docs/*", "/docs/a/b")).toEqual({ "*": "a/b" });
    expect(matchPath("/", "/")).toEqual({});
  });

  it("prefers the most specific route", () => {
    const routes = [{ path: "/*" }, { path: "/tokens/:id" }, { path: "/tokens/new" }, { path: "/" }];
    expect(findRoute(routes, "/tokens/new")?.route.path).toBe("/tokens/new");
    expect(findRoute(routes, "/tokens/abc")?.route.path).toBe("/tokens/:id");
    expect(findRoute(routes, "/elsewhere")?.route.path).toBe("/*");
    expect(findRoute(routes, "/")?.route.path).toBe("/");
  });

  it("builds paths with params and a query", () => {
    expect(buildPath("/tokens/:id", { id: "a/b" })).toBe("/tokens/a%2Fb");
    expect(buildPath("/sign-in", {}, { return_to: "/x", skip: undefined })).toBe("/sign-in?return_to=%2Fx");
  });
});

describe("return_to", () => {
  const base = "http://localhost:5173";
  it.each([
    ["/tokens", true],
    ["/tokens?x=1#y", true],
    ["//evil.com", false],
    ["/\\evil.com", false],
    ["http://localhost:5174/", true],
    ["http://127.0.0.1:3000/x", true],
    ["https://tasks.overbuilt.sh/inbox", true],
    ["https://overbuilt.sh", true],
    ["http://tasks.overbuilt.sh", false],
    ["https://overbuilt.sh.evil.com", false],
    ["https://evilovERbuilt.sh", false],
    ["https://user:pass@tasks.overbuilt.sh", false],
    ["javascript:alert(1)", false],
    ["", false],
  ])("%s → %s", (target, allowed) => {
    expect(isAllowedReturnTo(target, base)).toBe(allowed);
  });
});

describe("guard", () => {
  it("decides by auth requirement and session", () => {
    expect(guard("any", "loading")).toBe("render");
    expect(guard("required", "loading")).toBe("wait");
    expect(guard("required", "anonymous")).toBe("sign-in");
    expect(guard("required", "authenticated")).toBe("render");
    expect(guard("guest", "authenticated")).toBe("leave");
    expect(guard("guest", "anonymous")).toBe("render");
    expect(guard("required", "error")).toBe("error");
  });
});

describe("features and nav", () => {
  const Page = () => null;

  it("rejects bad ids and relative routes", () => {
    expect(() => defineFeature({ id: "Bad Id", routes: [] })).toThrow();
    expect(() => defineFeature({ id: "ok", routes: [{ path: "x", component: Page }] })).toThrow();
  });

  it("orders nav entries and groups them by section", () => {
    const nav = buildNav([
      defineFeature({ id: "b", routes: [{ path: "/b", component: Page }], nav: { label: "B", section: "Dev", order: 50 } }),
      defineFeature({ id: "home", routes: [{ path: "/", component: Page }], nav: { label: "Home", order: 0 } }),
      defineFeature({ id: "a", routes: [{ path: "/a", component: Page }], nav: { label: "A", section: "Account", order: 10 } }),
      defineFeature({ id: "hidden", routes: [{ path: "/h", component: Page }] }),
    ]);
    expect(nav.map((s) => [s.section, s.items.map((i) => i.label)])).toEqual([
      ["", ["Home"]],
      ["Account", ["A"]],
      ["Dev", ["B"]],
    ]);
    expect(nav[0]!.items[0]!.exact).toBe(true);
  });
});

describe("QueryClient", () => {
  it("shares one request between concurrent fetches", async () => {
    const client = new QueryClient();
    const fn = vi.fn(async () => 1);
    await Promise.all([client.fetch(["a"], fn), client.fetch(["a"], fn)]);
    expect(fn).toHaveBeenCalledTimes(1);
    expect(client.getState(["a"])).toMatchObject({ status: "success", data: 1 });
  });

  it("serves fresh data from cache and refetches when forced", async () => {
    const client = new QueryClient();
    let n = 0;
    const fn = async () => ++n;
    await client.fetch(["a"], fn, { staleTime: 60_000 });
    expect(await client.fetch(["a"], fn, { staleTime: 60_000 })).toBe(1);
    expect(await client.fetch(["a"], fn, { force: true })).toBe(2);
  });

  it("invalidates by prefix and refetches watched keys", async () => {
    const client = new QueryClient();
    let n = 0;
    const fn = async () => ++n;
    await client.fetch(["identity", "tokens"], fn);
    await client.fetch(["tasks", "x"], async () => "other");
    const unsubscribe = client.subscribe(["identity", "tokens"], () => undefined);
    await client.invalidate(["identity"]);
    expect(client.getData(["identity", "tokens"])).toBe(2);
    expect(client.getData(["tasks", "x"])).toBe("other");
    unsubscribe();
  });

  it("keeps old data when a refetch fails", async () => {
    const client = new QueryClient();
    await client.fetch(["a"], async () => "old");
    await expect(client.fetch(["a"], async () => Promise.reject(new Error("boom")), { force: true })).rejects.toThrow("boom");
    expect(client.getState(["a"])).toMatchObject({ status: "success", data: "old" });
  });

  it("ignores a stale response that lands after setData", async () => {
    const client = new QueryClient();
    let resolve!: (v: string) => void;
    const pending = client.fetch(["a"], () => new Promise<string>((r) => (resolve = r)));
    client.setData(["a"], "fresh");
    resolve("stale");
    await pending;
    expect(client.getData(["a"])).toBe("fresh");
  });

  it("clears cached data", async () => {
    const client = new QueryClient();
    await client.fetch(["a"], async () => 1);
    client.clear();
    expect(client.getData(["a"])).toBeUndefined();
  });

  it("hashes keys stably and matches prefixes", () => {
    expect(hashKey(["a", { y: 1, x: 2 }])).toBe(hashKey(["a", { x: 2, y: 1 }]));
    expect(keyStartsWith(["identity", "tokens", 1], ["identity"])).toBe(true);
    expect(keyStartsWith(["identity"], ["identity", "tokens"])).toBe(false);
    expect(keyStartsWith(["api", "identity"], ["identity"])).toBe(false);
  });
});
