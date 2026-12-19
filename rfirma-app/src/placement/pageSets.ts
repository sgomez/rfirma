//! El recuadro en espacio de usuario PDF, el conjunto de páginas, los modos de páginas y las operaciones puras sobre ellos, con la colocación guardada repartida en los modos. Sin React.

import { compressed, countsFromEnd, type PageSpan, pagesIn, spansOf } from "./pageSpans";

/** El recuadro en espacio de usuario PDF, con las esquinas ya ordenadas. */
export interface UserSpaceRect {
  /** Esquina inferior izquierda, eje X. */
  x0: number;
  /** Esquina inferior izquierda, eje Y. */
  y0: number;
  /** Esquina superior derecha, eje X. */
  x1: number;
  /** Esquina superior derecha, eje Y. */
  y1: number;
}

/**
 * En qué páginas se estampa el recuadro.
 *
 * Cruza tal cual lo lee `signing::pages::PageSet`: la palabra `"all"`, el
 * registro `{ only: [1, 3] }` con las páginas **1-based, ordenadas y sin
 * repetir**, o `{ relative: "1,-3--1" }`, lo escrito con alguna entrada contada
 * desde el final, que se resuelve en cada documento.
 */
export type PageSet = "all" | { only: number[] } | { relative: string };

/**
 * El recuadro colocado: **dónde y en qué páginas**.
 *
 * Sustituye al `SignaturePlacement { page, rect }` de v0.2. Es un registro
 * llano y no una unión de un brazo: un `kind` que nunca discrimina es ruido, y
 * el día que entre otra rama de colocación, `rect` y `pages` tendrán que
 * **desaparecer**, no convivir con ella.
 *
 * **«Colocado» no es una bandera: es tener al menos una página sellada**. Por eso no existe una
 * colocación con el conjunto vacío: quitar la última página devuelve `null`, que es exactamente
 * el estado del PDF recién abierto.
 */
export interface Placement {
  rect: UserSpaceRect;
  pages: PageSet;
}

/** Cuál de los tres modos de páginas del panel manda sobre el conjunto. */
export type PageMode = "single" | "these" | "all";

/** ¿Esta página lleva recuadro? */
export function sealsPage(pages: PageSet, page: number, pageCount: number): boolean {
  return sealedPages(pages, pageCount).includes(page);
}

/**
 * Las páginas que el conjunto nombra en un documento de `pageCount`.
 *
 * `"all"` y la lista completa dan lo mismo, igual que en `PageSet::resolved`.
 */
export function sealedPages(pages: PageSet, pageCount: number): number[] {
  if (pages === "all") {
    return Array.from({ length: Math.max(0, pageCount) }, (_, index) => index + 1);
  }
  if ("only" in pages) return pages.only;
  return pagesOfSpans(spansOf(pages.relative) ?? [], pageCount);
}

function pagesOfSpans(spans: readonly PageSpan[], pageCount: number): number[] {
  const pages = spans.flatMap((span) => pagesIn(span, pageCount) ?? []);
  return [...new Set(pages)].sort((a, b) => a - b);
}

/**
 * El conjunto ordenado y sin repetir, o `null` si no queda ninguna página.
 *
 * `null` no es un fallo. Sin páginas no hay colocación, y quien lo
 * reciba tiene que **borrar el recuadro**, no guardar un conjunto vacío —que el
 * puente leería como «la última página»—.
 */
export function pageSetOf(pages: Iterable<number>): { only: number[] } | null {
  const only = [...new Set(pages)].sort((a, b) => a - b);
  return only.length === 0 ? null : { only };
}

/** La primera página del conjunto: la que el visor abre y la que mide el panel. */
export function firstSealedPage(placement: Placement | null, pageCount: number): number | null {
  if (placement === null) return null;
  if (placement.pages === "all") return 1;
  return sealedPages(placement.pages, pageCount)[0] ?? null;
}

/** La página que mide el recuadro: la primera del conjunto que tiene el documento, o la 1. */
export function measuredPage(placement: Placement, pageCount: number): number {
  if (placement.pages === "all") return 1;
  return sealedPages(placement.pages, pageCount).find((page) => page <= pageCount) ?? 1;
}

const THE_LAST: PageSpan = {
  written: "-1",
  first: { page: 1, fromEnd: true },
  last: { page: 1, fromEnd: true },
};

/** Añade una página al conjunto, conservando lo que se escribe tal cual; la última entra como `-1`. Si ya estaba, no cambia nada. */
export function sealing(placement: Placement, page: number, pageCount: number): Placement {
  const { pages } = placement;
  if (sealsPage(pages, page, pageCount)) return placement;
  if (pages === "all") return placement;
  const spans = "only" in pages ? [] : (spansOf(pages.relative) ?? []);
  const asWritten = spans.filter((span) => keptAsWritten(span, pageCount));
  const fromStart =
    "only" in pages
      ? pages.only
      : pagesOfSpans(
          spans.filter((span) => !asWritten.includes(span)),
          pageCount,
        );
  const sealed =
    page === pageCount
      ? rewritten(fromStart, [...asWritten, THE_LAST])
      : rewritten([...fromStart, page], asWritten);
  return { ...placement, pages: sealed ?? pages };
}

/** Las entradas contadas desde el final y las que no caben en este documento, que puede tenerlas otro de la Firma masiva. */
function keptAsWritten(span: PageSpan, pageCount: number): boolean {
  return countsFromEnd(span) || pagesIn(span, pageCount) === null;
}

/** Las páginas sueltas en forma comprimida y, detrás, las entradas que se conservan tal como se escribieron. */
function rewritten(pages: Iterable<number>, asWritten: readonly PageSpan[]): PageSet | null {
  const only = pageSetOf(pages);
  if (asWritten.length === 0) return only;
  const written = asWritten.map((span) => span.written);
  const leading = only === null ? [] : [compressed(only.only)];
  return { relative: [...leading, ...written].join(",") };
}

/**
 * Quita una página del conjunto, y con la última **quita la colocación entera**.
 *
 * Lo que la cubre se resuelve antes de restar: quitar una de «todas» deja a las
 * demás nombradas una a una, y una entrada contada desde el final que la cubre
 * pasa a positivo. Las que no la cubren se quedan como se escribieron.
 */
export function unsealing(placement: Placement, page: number, pageCount: number): Placement | null {
  const rest = pagesUnsealing(placement.pages, page, pageCount);
  return rest === null ? null : { ...placement, pages: rest };
}

function pagesUnsealing(pages: PageSet, page: number, pageCount: number): PageSet | null {
  const others = (sealed: number) => sealed !== page;
  if (pages === "all" || "only" in pages) {
    return pageSetOf(sealedPages(pages, pageCount).filter(others));
  }
  const spans = spansOf(pages.relative) ?? [];
  const covers = (span: PageSpan) => (pagesIn(span, pageCount) ?? []).includes(page);
  const kept = spans.filter((span) => keptAsWritten(span, pageCount) && !covers(span));
  const resolved = spans.filter((span) => !kept.includes(span));
  return rewritten(pagesOfSpans(resolved, pageCount).filter(others), kept);
}

/**
 * El conjunto que guarda **cada modo** del bloque «Colocación».
 *
 * Los tres modos no se turnan sobre un mismo conjunto: cada uno recuerda el
 * suyo, y elegir otro **no reescribe el que dejas**. Sin esto, sellar la 2 en
 * `Solo 1 página` se sumaba a la 1 en vez de sustituirla, y volver a `Estas
 * páginas` traía lo que hubiera dejado el modo anterior en vez del rango que
 * se tecleó allí.
 *
 * `all` no necesita hueco: su conjunto es la palabra `"all"` y no hay nada que
 * recordar. `single` guarda **un número** y no un `PageSet` porque una página
 * es lo único que ese modo puede llegar a nombrar; el tipo lo dice mejor que
 * una invariante escrita al lado.
 *
 * El **recuadro es uno solo** y no vive aquí: es el mismo rectángulo mirado
 * desde los tres modos, y cambiar de modo no lo mueve.
 */
export interface PageSets {
  single: number | null;
  these: PageSet | null;
}

/** El documento recién abierto: ningún modo ha nombrado todavía una página. */
export const NO_PAGE_SETS: PageSets = { single: null, these: null };

/** El conjunto del modo activo, que es el único que manda sobre la firma. */
export function pagesOf(sets: PageSets, mode: PageMode): PageSet | null {
  if (mode === "all") return "all";
  if (mode === "these") return sets.these;
  return sets.single === null ? null : { only: [sets.single] };
}

/**
 * La colocación que ve el resto de la ventana: el recuadro compartido y el
 * conjunto del modo activo.
 *
 * Colocado sigue siendo tener páginas, solo que ahora «tener
 * páginas» se pregunta **por modo**: con el recuadro puesto y `Estas páginas`
 * sin rango, no hay colocación aunque `single` sí tenga la suya.
 */
export function placementOf(
  rect: UserSpaceRect | null,
  sets: PageSets,
  mode: PageMode,
): Placement | null {
  if (rect === null) return null;
  const pages = pagesOf(sets, mode);
  return pages === null ? null : { rect, pages };
}

/** Guarda `pages` en el modo activo. Los otros dos **no se tocan**. */
export function storing(
  sets: PageSets,
  mode: PageMode,
  pages: PageSet | null,
  pageCount: number,
): PageSets {
  // «Todas» no tiene conjunto que guardar: es la palabra, siempre la misma.
  if (mode === "all") return sets;
  if (mode === "these") return { ...sets, these: pages };
  return { ...sets, single: pages === null ? null : (sealedPages(pages, pageCount)[0] ?? null) };
}

/**
 * El modo que se activa, sembrada **solo si nunca tuvo conjunto propio**.
 *
 * Es la mitad que sigue debiéndose a la ficha: estrenar `Estas páginas` viniendo
 * de `Solo 1 página` = 3 arranca con `3` escrito. Lo que ya no ocurre es lo
 * contrario —volver a un modo que ya se usó trae **lo suyo**, no lo de la
 * anterior—, y por eso la siembra mira primero si hay algo guardado.
 *
 * `fallback` es la página que se está mirando: la única respuesta razonable
 * cuando `Solo 1 página` se estrena sin nada colocado en ninguna parte.
 */
export function activating(
  sets: PageSets,
  mode: PageMode,
  previous: PageSet | null,
  pageCount: number,
  fallback: number,
): PageSets {
  if (mode === "all") return sets;
  if (mode === "these") {
    return sets.these === null ? { ...sets, these: previous } : sets;
  }
  if (sets.single !== null) return sets;
  const first = previous === null ? null : (sealedPages(previous, pageCount)[0] ?? null);
  return { ...sets, single: first ?? fallback };
}

/**
 * La colocación **entera**, tal y como la guarda la ventana.
 *
 * Un rectángulo, tres conjuntos —uno por modo— y cuál de ellos manda. Lo que
 * cruza a firmar es el `Placement` que sale de las tres, no esto: aquí vive el
 * estado de la interfaz, y ahí fuera solo se puede firmar en un sitio.
 */
export interface Placing {
  rect: UserSpaceRect | null;
  sets: PageSets;
  mode: PageMode;
}

/**
 * La colocación guardada en la fila, repartida en los tres modos.
 *
 * El modo activo es **el que explica el conjunto sin inventar nada**: una
 * página sola es `Solo 1 página`, la palabra `"all"` es `Todas las páginas` y
 * cualquier otra cosa es `Estas páginas`. Los demás arrancan vacías a propósito
 * —no se rellenan «por si acaso»— para que la primera vez que se elijan se
 * siembren de esta, que es lo que pide la ficha.
 */
export function placingFrom(placement: Placement | null, pageCount: number): Placing {
  if (placement === null) return { rect: null, sets: NO_PAGE_SETS, mode: "single" };
  const { rect, pages } = placement;
  if (pages === "all") return { rect, sets: NO_PAGE_SETS, mode: "all" };
  if ("relative" in pages) return { rect, sets: { single: null, these: pages }, mode: "these" };
  const only = sealedPages(pages, pageCount);
  if (only.length === 1 && only[0] !== undefined) {
    return { rect, sets: { single: only[0], these: null }, mode: "single" };
  }
  return { rect, sets: { single: null, these: pages }, mode: "these" };
}

/** El recuadro llevado a `rect`, sin tocar el conjunto de ningún modo: es un solo campo replicado. */
export function movingTo(placing: Placing, rect: UserSpaceRect): Placing {
  return { ...placing, rect };
}

/**
 * Sellar `page` con el recuadro en `rect`, del botón o de un trazo.
 *
 * En «Solo 1 página» sustituye, en los otros dos modos añade y, sin nada colocado, el conjunto nace del modo.
 */
export function sealingAt(
  placing: Placing,
  page: number,
  rect: UserSpaceRect,
  pageCount: number,
): Placing {
  const { sets, mode } = placing;
  const pages = pagesSealingAt(placementOf(placing.rect, sets, mode), mode, page, pageCount);
  return { rect, sets: storing(sets, mode, pages, pageCount), mode };
}

function pagesSealingAt(
  current: Placement | null,
  mode: PageMode,
  page: number,
  pageCount: number,
): PageSet {
  if (current === null && mode === "these" && page === pageCount) return { relative: "-1" };
  if (current === null) return mode === "all" ? "all" : { only: [page] };
  if (mode === "single") return { only: [page] };
  return sealing(current, page, pageCount).pages;
}

/** Quitar `page` del conjunto del modo activo; el recuadro se queda donde estaba. */
export function unsealingAt(placing: Placing, page: number, pageCount: number): Placing {
  const current = placementOf(placing.rect, placing.sets, placing.mode);
  if (current === null) return placing;
  const rest = unsealing(current, page, pageCount);
  return {
    ...placing,
    sets: storing(placing.sets, placing.mode, rest?.pages ?? null, pageCount),
  };
}

/** El recuadro dentro de `page`: el mismo si cabe, pegado al borde más cercano si no, y reducido si no cabe entero. */
export function insidePage(rect: UserSpaceRect, page: UserSpaceRect): UserSpaceRect {
  const fits = rect.x0 >= page.x0 && rect.y0 >= page.y0 && rect.x1 <= page.x1 && rect.y1 <= page.y1;
  if (fits) return rect;
  const [x0, x1] = alongAxis(rect.x0, rect.x1, page.x0, page.x1);
  const [y0, y1] = alongAxis(rect.y0, rect.y1, page.y0, page.y1);
  return { x0, y0, x1, y1 };
}

function alongAxis(start: number, end: number, low: number, high: number): [number, number] {
  const length = Math.min(end - start, high - low);
  const from = Math.min(Math.max(start, low), high - length);
  return [from, from + length];
}
