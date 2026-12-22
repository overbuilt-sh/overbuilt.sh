import { describe, expect, it } from "vitest";
import { faviconUrls } from "./favicon";

describe("faviconUrls", () => {
  it("asks the link's own site, dropping the path, query and credentials", () => {
    const urls = faviconUrls("https://me:secret@github.com/a/b/pull/1?token=x#y");
    expect(urls[0]).toBe("https://github.com/favicon.ico");
    expect(urls.every((u) => u.startsWith("https://github.com/") && !u.includes("secret") && !u.includes("token"))).toBe(true);
  });

  it("uses https for http links, and keeps an https port", () => {
    expect(faviconUrls("http://example.com:8080/x")[0]).toBe("https://example.com/favicon.ico");
    expect(faviconUrls("https://example.com:8443/x")[0]).toBe("https://example.com:8443/favicon.ico");
  });

  it("has nothing for what isn't a web link", () => {
    expect(faviconUrls("not a link")).toEqual([]);
    expect(faviconUrls("mailto:ada@example.com")).toEqual([]);
  });
});
