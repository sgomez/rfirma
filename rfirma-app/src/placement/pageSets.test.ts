import { describe, expect, it } from "vitest";
import {
  activating,
  firstSealedPage,
  insidePage,
  NO_PAGE_SETS,
  type PageSets,
  pageSetOf,
  pagesOf,
  placementOf,
  sealedPages,
  sealing,
  sealingAt,
  sealsPage,
  storing,
  unsealing,
} from "./pageSets";

describe("el conjunto de páginas", () => {
  const rect = { x0: 50, y0: 60, x1: 250, y1: 140 };

  it("seals every page of the set and no other", () => {
    expect(sealsPage({ only: [1, 3] }, 1, 27)).toBe(true);
    expect(sealsPage({ only: [1, 3] }, 2, 27)).toBe(false);
    expect(sealsPage("all", 27, 27)).toBe(true);
  });

  /** El ID-91 del backend, en el lado de la ventana: «todas» y la lista completa son lo mismo. */
  it("names the same pages as the full list when it says all", () => {
    expect(sealedPages("all", 3)).toEqual([1, 2, 3]);
    expect(sealedPages({ only: [3, 1] }, 3)).toEqual([3, 1]);
  });

  it("orders and deduplicates what it is given", () => {
    expect(pageSetOf([3, 1, 3])).toEqual({ only: [1, 3] });
  });

  /** ID-92: un conjunto vacío no es una colocación, es la ausencia de una. */
  it("is nothing at all when no page is left", () => {
    expect(pageSetOf([])).toBeNull();
  });

  it("opens on the first page of the set", () => {
    expect(firstSealedPage(null, 10)).toBeNull();
    expect(firstSealedPage({ rect, pages: { only: [3, 7] } }, 10)).toBe(3);
    expect(firstSealedPage({ rect, pages: "all" }, 10)).toBe(1);
  });

  it("adds a page without touching the rectangle", () => {
    expect(sealing({ rect, pages: { only: [3] } }, 7, 10)).toEqual({
      rect,
      pages: { only: [3, 7] },
    });
  });

  it("changes nothing when every page is already sealed", () => {
    const all = { rect, pages: "all" } as const;

    expect(sealing(all, 7, 10)).toBe(all);
  });

  it("spells out the rest of the pages when one is taken off all of them", () => {
    expect(unsealing({ rect, pages: "all" }, 2, 3)).toEqual({ rect, pages: { only: [1, 3] } });
  });

  /** ID-92: quitar la última página devuelve al estado del PDF recién abierto. */
  it("takes the whole placement away with the last page of the set", () => {
    expect(unsealing({ rect, pages: { only: [3] } }, 3, 10)).toBeNull();
  });
});

describe("las páginas contadas desde el final", () => {
  const rect = { x0: 50, y0: 60, x1: 250, y1: 140 };

  it("resolves against the document in front, without trimming", () => {
    expect(sealedPages({ relative: "1-3,-3--1" }, 7)).toEqual([1, 2, 3, 5, 6, 7]);
    expect(sealedPages({ relative: "2--1" }, 4)).toEqual([2, 3, 4]);
    expect(sealsPage({ relative: "-1" }, 7, 7)).toBe(true);
    expect(sealsPage({ relative: "-1" }, 6, 7)).toBe(false);
    expect(firstSealedPage({ rect, pages: { relative: "-3--1" } }, 7)).toBe(5);
  });

  it("keeps the entry from the end that sealing a page does not touch", () => {
    expect(sealing({ rect, pages: { relative: "-1" } }, 2, 7)).toEqual({
      rect,
      pages: { relative: "2,-1" },
    });
    expect(sealing({ rect, pages: { relative: "1-3,-3--1" } }, 4, 10)).toEqual({
      rect,
      pages: { relative: "1-4,-3--1" },
    });
  });

  it("changes nothing when the page sealed is already covered from the end", () => {
    const last = { rect, pages: { relative: "-1" } };

    expect(sealing(last, 7, 7)).toBe(last);
  });

  it("writes the last page as -1 when it is sealed under «several»", () => {
    expect(sealing({ rect, pages: { only: [2] } }, 7, 7)).toEqual({
      rect,
      pages: { relative: "2,-1" },
    });
    const nothing = { rect: null, sets: NO_PAGE_SETS, mode: "these" as const };
    expect(sealingAt(nothing, 7, rect, 7).sets.these).toEqual({ relative: "-1" });
  });

  it("turns the entry from the end that covers the page taken off into pages", () => {
    expect(unsealing({ rect, pages: { relative: "-3--1" } }, 7, 7)).toEqual({
      rect,
      pages: { only: [5, 6] },
    });
  });

  it("keeps the entries from the end that do not cover the page taken off", () => {
    expect(unsealing({ rect, pages: { relative: "2,4,-1" } }, 2, 7)).toEqual({
      rect,
      pages: { relative: "4,-1" },
    });
    expect(unsealing({ rect, pages: { relative: "-1,-5--4" } }, 7, 7)).toEqual({
      rect,
      pages: { relative: "-5--4" },
    });
  });

  it("takes the whole placement away when the only page from the end is taken off", () => {
    expect(unsealing({ rect, pages: { relative: "-1" } }, 7, 7)).toBeNull();
  });
});

describe("las páginas que el documento delante no tiene", () => {
  const rect = { x0: 50, y0: 60, x1: 250, y1: 140 };

  it("keeps them as written when a page is sealed", () => {
    expect(sealing({ rect, pages: { relative: "5,-1" } }, 1, 4)).toEqual({
      rect,
      pages: { relative: "1,5,-1" },
    });
  });

  it("keeps them as written when a page is taken off", () => {
    expect(unsealing({ rect, pages: { relative: "3,-1" } }, 1, 1)).toEqual({
      rect,
      pages: { relative: "3" },
    });
  });
});

/**
 * El conjunto propio de cada modo (#188).
 *
 * Las tres funciones son la respuesta entera al fallo: sin ellas, el modo
 * activo reescribía el que dejabas y `Solo 1 página` acababa nombrando tres.
 */
describe("los tres conjuntos del bloque «Colocación»", () => {
  const rect = { x0: 100, y0: 100, x1: 300, y1: 180 };
  const sets: PageSets = { single: 3, these: { only: [2, 5] } };

  it("reads the set of the mode in charge, and only that one", () => {
    expect(pagesOf(sets, "single")).toEqual({ only: [3] });
    expect(pagesOf(sets, "these")).toEqual({ only: [2, 5] });
    expect(pagesOf(sets, "all")).toBe("all");
  });

  it("has no placement without a box, and none for a mode that names no page", () => {
    expect(placementOf(null, sets, "single")).toBeNull();
    // ID-92 preguntado por modo: el recuadro está puesto, pero «Estas
    // páginas» no nombra ninguna, así que con ella delante no hay colocación.
    expect(placementOf(rect, { single: 3, these: null }, "these")).toBeNull();
    expect(placementOf(rect, sets, "these")).toEqual({ rect, pages: { only: [2, 5] } });
  });

  it("stores in the mode in charge and leaves the other two alone", () => {
    expect(storing(sets, "single", { only: [7] }, 8)).toEqual({
      single: 7,
      these: { only: [2, 5] },
    });
    expect(storing(sets, "these", { only: [1, 4] }, 8)).toEqual({
      single: 3,
      these: { only: [1, 4] },
    });
    // «Todas» no tiene conjunto que guardar: es la palabra, siempre la misma.
    expect(storing(sets, "all", "all", 8)).toBe(sets);
  });

  /** Una página es lo único que ese modo puede nombrar, venga lo que venga. */
  it("keeps a single page under «one page only», never a set", () => {
    expect(storing(sets, "single", { only: [4, 9] }, 12).single).toBe(4);
    expect(storing(sets, "single", "all", 12).single).toBe(1);
    expect(storing(sets, "single", null, 12).single).toBeNull();
  });

  it("seeds a mode the first time it is chosen, and never again", () => {
    // Se estrena: hereda la 3 del conjunto que venía, que es lo que pide la
    // ficha —«el campo arranca con esa misma página escrita»—.
    expect(activating(NO_PAGE_SETS, "these", { only: [3] }, 8, 1).these).toEqual({ only: [3] });
    // Ya tenía el suyo: vuelve lo suyo, y no lo que dejó el modo anterior.
    expect(activating(sets, "these", { only: [3] }, 8, 1).these).toEqual({ only: [2, 5] });
    expect(activating(sets, "single", "all", 8, 1).single).toBe(3);
  });

  /** Sin nada colocado en ninguna parte, la única respuesta es la que se mira. */
  it("falls back to the page on screen when nothing has ever been placed", () => {
    expect(activating(NO_PAGE_SETS, "single", null, 8, 6).single).toBe(6);
  });
});

describe("el recuadro metido en la página", () => {
  const portrait = { x0: 0, y0: 0, x1: 595, y1: 842 };

  it("leaves a box that fits where it is", () => {
    const rect = { x0: 50, y0: 60, x1: 250, y1: 140 };

    expect(insidePage(rect, portrait)).toBe(rect);
  });

  it("pushes a box past the right edge back against it, keeping its size", () => {
    expect(insidePage({ x0: 600, y0: 40, x1: 800, y1: 120 }, portrait)).toEqual({
      x0: 395,
      y0: 40,
      x1: 595,
      y1: 120,
    });
  });

  it("pushes a box below the bottom edge up against it", () => {
    expect(insidePage({ x0: 50, y0: -30, x1: 250, y1: 50 }, portrait)).toEqual({
      x0: 50,
      y0: 0,
      x1: 250,
      y1: 80,
    });
  });

  it("works on a page whose user space does not start at the origin", () => {
    const shifted = { x0: 100, y0: 200, x1: 695, y1: 1042 };

    expect(insidePage({ x0: 10, y0: 1000, x1: 210, y1: 1080 }, shifted)).toEqual({
      x0: 100,
      y0: 962,
      x1: 300,
      y1: 1042,
    });
  });

  it("shrinks a box larger than the page until it fits", () => {
    expect(insidePage({ x0: -10, y0: 100, x1: 700, y1: 180 }, portrait)).toEqual({
      x0: 0,
      y0: 100,
      x1: 595,
      y1: 180,
    });
  });
});
