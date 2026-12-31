import { describe, expect, it } from "vitest";
import { inMegabytes } from "./megabytes";

const MB = 1024 * 1024;

describe("sizes in megabytes", () => {
  it.each(["es", "ca", "eu", "gl"])("writes the decimals the way of %s", (language) => {
    expect(inMegabytes(25 * MB + 1, language)).toBe("25,1");
  });

  it("writes them with a point in English", () => {
    expect(inMegabytes(25 * MB + 1, "en")).toBe("25.1");
  });

  it("leaves a whole size without decimals", () => {
    expect(inMegabytes(32 * MB, "es")).toBe("32");
  });

  it("rounds up to the tenth, never down", () => {
    expect(inMegabytes(31.01 * MB, "es")).toBe("31,1");
  });
});
