import { describe, expect, it } from "vitest";
import { formatPageRange, parsePageRange } from "./pageRange";
import { unsealing } from "./pageSets";

/** El recuadro no importa aquí: lo que se prueba es el conjunto. */
const rect = { x0: 0, y0: 0, x1: 10, y1: 10 };

// Grada A: aritmética pura, sin componente ni catálogo (TD-29).
describe("parsePageRange", () => {
  it("reads the everyday print format", () => {
    expect(parsePageRange("1,2-3,10-20", 27)).toEqual({
      ok: true,
      pages: { only: [1, 2, 3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20] },
    });
  });

  it("accepts spaces around the entries, but not inside a range", () => {
    expect(parsePageRange(" 1 , 2-3 ", 27)).toEqual({ ok: true, pages: { only: [1, 2, 3] } });
    expect(parsePageRange("2 - 3", 27)).toEqual({
      ok: false,
      error: { kind: "malformed", entry: "2 - 3" },
    });
  });

  it("leaves the set empty on an empty field, which is not a failure", () => {
    expect(parsePageRange("", 27)).toEqual({ ok: true, pages: null });
    expect(parsePageRange("   ", 27)).toEqual({ ok: true, pages: null });
  });

  it("merges overlaps and duplicates instead of repeating a page", () => {
    expect(parsePageRange("1-3,2-5,3,3", 27)).toEqual({
      ok: true,
      pages: { only: [1, 2, 3, 4, 5] },
    });
  });

  it("orders the set even when it is typed backwards", () => {
    expect(parsePageRange("10,2", 27)).toEqual({ ok: true, pages: { only: [2, 10] } });
  });

  it("refuses a page the document does not have, naming the highest one written", () => {
    expect(parsePageRange("99", 27)).toEqual({
      ok: false,
      error: { kind: "beyond", page: 99, pageCount: 27 },
    });
    expect(parsePageRange("10-40", 27)).toEqual({
      ok: false,
      error: { kind: "beyond", page: 40, pageCount: 27 },
    });
  });

  it("refuses a range that runs backwards", () => {
    expect(parsePageRange("3-1", 27)).toEqual({
      ok: false,
      error: { kind: "reversed", entry: "3-1" },
    });
  });

  it("refuses page zero, because the first one is the 1", () => {
    expect(parsePageRange("0", 27)).toEqual({ ok: false, error: { kind: "zero" } });
    expect(parsePageRange("0-3", 27)).toEqual({ ok: false, error: { kind: "zero" } });
  });

  it("refuses a separator it does not understand instead of reading half of it", () => {
    expect(parsePageRange("1;2", 27)).toEqual({
      ok: false,
      error: { kind: "malformed", entry: "1;2" },
    });
    expect(parsePageRange("1,2;3", 27)).toEqual({
      ok: false,
      error: { kind: "malformed", entry: "2;3" },
    });
  });

  it("reads the pages counted from the end as written, without resolving them away", () => {
    expect(parsePageRange("-1", 7)).toEqual({ ok: true, pages: { relative: "-1" } });
    expect(parsePageRange("-3--1", 7)).toEqual({ ok: true, pages: { relative: "-3--1" } });
    expect(parsePageRange("2--1", 7)).toEqual({ ok: true, pages: { relative: "2--1" } });
    expect(parsePageRange(" 1-3 , -3--1 ", 7)).toEqual({
      ok: true,
      pages: { relative: "1-3,-3--1" },
    });
  });

  it("refuses a range from the end that runs out of the document, even in part", () => {
    expect(parsePageRange("-3--1", 2)).toEqual({
      ok: false,
      error: { kind: "beyond", page: 3, pageCount: 2 },
    });
    expect(parsePageRange("1,-5", 3)).toEqual({
      ok: false,
      error: { kind: "beyond", page: 5, pageCount: 3 },
    });
    expect(parsePageRange("4--1", 3)).toEqual({
      ok: false,
      error: { kind: "beyond", page: 4, pageCount: 3 },
    });
  });

  it("refuses a range from the end that runs backwards", () => {
    expect(parsePageRange("-1--3", 7)).toEqual({
      ok: false,
      error: { kind: "reversed", entry: "-1--3" },
    });
    expect(parsePageRange("7--3", 7)).toEqual({
      ok: false,
      error: { kind: "reversed", entry: "7--3" },
    });
  });

  it("refuses page zero counted from the end too", () => {
    expect(parsePageRange("-0", 7)).toEqual({ ok: false, error: { kind: "zero" } });
  });

  it("refuses what is not the syntax of pages", () => {
    expect(parsePageRange("--1", 7)).toEqual({
      ok: false,
      error: { kind: "malformed", entry: "--1" },
    });
    expect(parsePageRange("1---2", 7)).toEqual({
      ok: false,
      error: { kind: "malformed", entry: "1---2" },
    });
  });

  it("stops at the first entry it cannot resolve, and does not pile up complaints", () => {
    expect(parsePageRange("3-1,99", 27)).toEqual({
      ok: false,
      error: { kind: "reversed", entry: "3-1" },
    });
  });
});

describe("formatPageRange", () => {
  it("compresses runs and leaves singles alone", () => {
    expect(formatPageRange({ only: [3, 10, 11, 13, 14, 15] }, 27)).toBe("3,10-11,13-15");
  });

  it("writes «all» as the whole document", () => {
    expect(formatPageRange("all", 4)).toBe("1-4");
  });

  it("compresses a pair as a range, not as two numbers", () => {
    expect(formatPageRange({ only: [10, 11] }, 27)).toBe("10-11");
  });

  it("rewrites the field when a page is unsealed from the viewer (ID-99)", () => {
    const parsed = parsePageRange("3,10-20", 27);
    if (!parsed.ok || parsed.pages === null) throw new Error("3,10-20 has to parse");

    const left = unsealing({ rect, pages: parsed.pages }, 12, 27);

    expect(left && formatPageRange(left.pages, 27)).toBe("3,10-11,13-20");
  });

  it("writes the pages counted from the end as they were written", () => {
    expect(formatPageRange({ relative: "1-3,-3--1" }, 7)).toBe("1-3,-3--1");
  });

  it("round-trips whatever it wrote", () => {
    const written = formatPageRange({ only: [1, 2, 3, 10, 11, 12] }, 27);

    expect(parsePageRange(written, 27)).toEqual({
      ok: true,
      pages: { only: [1, 2, 3, 10, 11, 12] },
    });
  });
});
