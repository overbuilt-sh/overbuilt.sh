import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { LOGO_FILES, logoFor } from "./logo";

describe("logoFor", () => {
  it("knows apps by how their name starts", () => {
    expect(logoFor("ChatGPT")).toBe("openai");
    expect(logoFor("opencode")).toBe("opencode");
    expect(logoFor("Claude")).toBe("claude-color");
    expect(logoFor("Claude Code (overbuilt-tasks)")).toBe("claudecode-color");
    expect(logoFor("gemini-cli-mcp-client")).toBe("geminicli-color");
  });

  it("matches whole words only, and leaves the rest without one", () => {
    expect(logoFor("Amplitude")).toBeNull();
    expect(logoFor("Not Cursor")).toBeNull();
    expect(logoFor("Unnamed app")).toBeNull();
    expect(logoFor("")).toBeNull();
  });

  it("has every file it names", () => {
    for (const file of LOGO_FILES) expect(existsSync(fileURLToPath(new URL(`./logos/${file}.svg`, import.meta.url))), file).toBe(true);
  });
});
