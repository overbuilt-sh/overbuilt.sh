import { describe, expect, it } from "vitest";
import { isUpload } from "./markdown";

describe("isUpload", () => {
  const api = "https://api.overbuilt.sh";
  const id = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
  it("allows only files uploaded to the api", () => {
    expect(isUpload(`${api}/tasks/v1/uploads/${id}`, api)).toBe(true);
    expect(isUpload(`${api}/tasks/v1/uploads/${id}/../../me`, api)).toBe(false);
    expect(isUpload(`https://api.overbuilt.sh.evil.com/tasks/v1/uploads/${id}`, api)).toBe(false);
    expect(isUpload("https://tracker.example/pixel.gif", api)).toBe(false);
    expect(isUpload(`/tasks/v1/uploads/${id}`, "")).toBe(false);
  });
});
