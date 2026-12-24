import { describe, expect, it } from "vitest";
import { isUuid } from "./caseLabels";

describe("isUuid", () => {
  it("ID contoh tidak dianggap UUID backend", () => {
    expect(isUuid("KAS-042")).toBe(false);
    expect(isUuid("demo-kasus-1")).toBe(false);
    expect(isUuid("")).toBe(false);
  });

  it("UUID v4 dari backend diterima", () => {
    expect(isUuid("3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f0a3b")).toBe(true);
    expect(isUuid("3F2B9C1E-8A4D-4F6E-9B2A-1C7D5E8F0A3B")).toBe(true);
  });
});
