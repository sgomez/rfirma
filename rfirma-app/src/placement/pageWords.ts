//! PROTOTIPO: el eco de «Varias» en palabras para los casos que se dicen igual en todo idioma, y en números del documento delante para el resto.

import { parsePageRange } from "./pageRange";
import { sealedPages } from "./pageSets";
import { type PageSpan, spansOf } from "./pageSpans";

type Said =
  | { kind: "page"; page: number }
  | { kind: "pages"; from: number; to: number }
  | { kind: "last" }
  | { kind: "lastOnes"; count: number }
  | { kind: "toTheLast"; from: number };

function saidOf({ first, last }: PageSpan): Said | null {
  if (!first.fromEnd && !last.fromEnd) {
    return first.page === last.page
      ? { kind: "page", page: first.page }
      : { kind: "pages", from: first.page, to: last.page };
  }
  if (!last.fromEnd || last.page !== 1) return null;
  if (!first.fromEnd) return { kind: "toTheLast", from: first.page };
  return first.page === 1 ? { kind: "last" } : { kind: "lastOnes", count: first.page };
}

function alone(said: Said): string {
  switch (said.kind) {
    case "page":
      return `La página ${said.page}`;
    case "pages":
      return `De la página ${said.from} a la ${said.to}`;
    case "last":
      return "La última página";
    case "lastOnes":
      return `Las ${said.count} últimas páginas`;
    case "toTheLast":
      return `De la página ${said.from} a la última`;
  }
}

function inList(said: Said): string {
  switch (said.kind) {
    case "page":
      return `${said.page}`;
    case "pages":
      return `${said.from} a ${said.to}`;
    case "last":
      return "la última";
    case "lastOnes":
      return `las ${said.count} últimas`;
    case "toTheLast":
      return `${said.from} a la última`;
  }
}

function joined(items: readonly string[]) {
  return items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} y ${items.at(-1)}`;
}

function runsOf(pages: readonly number[]): Said[] {
  const runs: Said[] = [];
  for (const page of pages) {
    const previous = runs.at(-1);
    if (previous?.kind === "page" && previous.page === page - 1) {
      runs[runs.length - 1] = { kind: "pages", from: previous.page, to: page };
    } else if (previous?.kind === "pages" && previous.to === page - 1) {
      runs[runs.length - 1] = { ...previous, to: page };
    } else {
      runs.push({ kind: "page", page });
    }
  }
  return runs;
}

function said(items: readonly Said[]): string {
  const [only] = items;
  if (items.length === 1 && only !== undefined) return alone(only);
  return `Las páginas ${joined(items.map(inList))}`;
}

/** Lo tecleado, dicho; `null` si no se entiende o no se resuelve en un documento de `pageCount`. */
export function pagesInWords(text: string, pageCount: number): string | null {
  const spans = spansOf(text);
  if (spans === null || spans.length === 0) return null;
  const items = spans.map(saidOf);
  if (items.every((item) => item !== null)) return said(items as Said[]);
  const typed = parsePageRange(text, pageCount);
  if (!typed.ok || typed.pages === null) return null;
  const pages = sealedPages(typed.pages, pageCount);
  const resolved = said(runsOf(pages));
  return `En este documento, ${resolved.charAt(0).toLowerCase()}${resolved.slice(1)}`;
}
