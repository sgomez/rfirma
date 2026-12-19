//! El conjunto de páginas tecleado (`1,2-3,10-20`, `-3--1` desde el final) y su camino de vuelta a texto. Sin React.

import { type PageSet, pageSetOf, sealedPages } from "./pageSets";
import { compressed, countsFromEnd, type PageSpan, pagesIn, spanOf } from "./pageSpans";

/**
 * Por qué no se puede resolver lo tecleado. Es una **situación**, con los datos
 * que su frase necesita, y no una cadena ya redactada: quien la enseña es la
 * vista, que sabe en qué idioma está.
 */
export type PageRangeError =
  /** Se ha nombrado una página que el documento no tiene: `99` en uno de 27. */
  | { kind: "beyond"; page: number; pageCount: number }
  /** El rango va al revés: `3-1`. */
  | { kind: "reversed"; entry: string }
  /** No hay página 0: la primera es la 1. */
  | { kind: "zero" }
  /** No es un número ni un rango: `1;2;3`, `a`, `--1`. */
  | { kind: "malformed"; entry: string };

/**
 * Lo tecleado, ya resuelto.
 *
 * `pages: null` **no es un fallo**: es el campo vacío, y desemboca en el mismo
 * sitio que el PDF recién abierto —sin colocación— porque «colocado es tener
 * páginas».
 */
export type PageRangeResult =
  | { ok: true; pages: PageSet | null }
  | { ok: false; error: PageRangeError };

/**
 * Lo tecleado → el conjunto, o la primera situación que lo impide.
 *
 * Se para en la **primera** entrada que no se resuelve, leyendo de izquierda a
 * derecha: quien escribe corrige una cosa cada vez. Con alguna entrada contada
 * desde el final, el conjunto guarda lo escrito, que es lo que se recuerda.
 */
export function parsePageRange(text: string, pageCount: number): PageRangeResult {
  const trimmed = text.trim();
  if (trimmed === "") return { ok: true, pages: null };

  const entries: string[] = [];
  const pages: number[] = [];
  let relative = false;
  for (const raw of trimmed.split(",")) {
    const entry = raw.trim();
    const span = spanOf(entry);
    if (span === null) return { ok: false, error: { kind: "malformed", entry } };
    const error = troubleOf(span, pageCount);
    if (error !== null) return { ok: false, error };
    const resolved = pagesIn(span, pageCount);
    if (resolved === null) return { ok: false, error: { kind: "reversed", entry } };

    entries.push(entry);
    pages.push(...resolved);
    relative ||= countsFromEnd(span);
  }

  return { ok: true, pages: relative ? { relative: entries.join(",") } : pageSetOf(pages) };
}

function troubleOf(span: PageSpan, pageCount: number): PageRangeError | null {
  const { first, last } = span;
  if (first.page === 0 || last.page === 0) return { kind: "zero" };
  const backwards = first.fromEnd ? last.page > first.page : last.page < first.page;
  if (first.fromEnd === last.fromEnd && backwards) return { kind: "reversed", entry: span.written };
  // Se denuncia el número más alto, que es el que se ha escrito de más.
  const highest = Math.max(first.page, last.page);
  if (highest > pageCount) return { kind: "beyond", page: highest, pageCount };
  return null;
}

/**
 * El conjunto → lo tecleado, en **forma comprimida**, o tal como se escribió si
 * cuenta desde el final.
 *
 * Sellar o quitar una página desde el visor reescribe el campo, y así los dos
 * caminos —teclear y pulsar— no pueden discrepar.
 */
export function formatPageRange(pages: PageSet, pageCount: number): string {
  if (typeof pages === "object" && "relative" in pages) return pages.relative;
  return compressed(sealedPages(pages, pageCount));
}
