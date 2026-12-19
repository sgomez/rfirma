//! El eco de «Varias»: lo tecleado dicho en palabras si cada entrada se dice igual en todos los idiomas, o en números del documento delante si no, redactado con el catálogo.

import type { useTranslation } from "react-i18next";
import { parsePageRange } from "./pageRange";
import { sealedPages } from "./pageSets";
import { type PageSpan, spansOf } from "./pageSpans";

type Translate = ReturnType<typeof useTranslation>["t"];

/** Una entrada que se dice en palabras. */
type Said =
  | { kind: "page"; page: number }
  | { kind: "pages"; from: number; to: number }
  | { kind: "last" }
  | { kind: "lastOnes"; count: number }
  | { kind: "toTheLast"; from: number };

/** Un tramo de páginas ya resueltas. */
type Run = Extract<Said, { kind: "page" | "pages" }>;

/** Lo que dice el eco: las entradas tal como se escribieron o, si alguna no se dice en palabras, las páginas del documento delante. */
export type PagesEcho =
  | { inThisDocument: false; said: Said[] }
  | { inThisDocument: true; said: Run[] };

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

function runsOf(pages: readonly number[]): Run[] {
  const runs: Run[] = [];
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

/** Lo tecleado, por decir; `null` si está vacío o no se resuelve en un documento de `pageCount`. */
export function pagesEchoIn(text: string, pageCount: number): PagesEcho | null {
  const typed = parsePageRange(text, pageCount);
  if (!typed.ok || typed.pages === null) return null;
  const said = (spansOf(text.trim()) ?? []).map(saidOf);
  if (said.every((entry) => entry !== null)) return { said, inThisDocument: false };
  return { said: runsOf(sealedPages(typed.pages, pageCount)), inThisDocument: true };
}

function alone(said: Said, t: Translate): string {
  switch (said.kind) {
    case "page":
      return t("panel.placement.echo.page", { page: said.page });
    case "pages":
      return t("panel.placement.echo.pages", { from: said.from, to: said.to });
    case "last":
      return t("panel.placement.echo.last");
    case "lastOnes":
      return t("panel.placement.echo.lastOnes", { count: said.count });
    case "toTheLast":
      return t("panel.placement.echo.toTheLast", { from: said.from });
  }
}

function inList(said: Said, t: Translate): string {
  switch (said.kind) {
    case "page":
      return `${said.page}`;
    case "pages":
      return t("panel.placement.echo.item.pages", { from: said.from, to: said.to });
    case "last":
      return t("panel.placement.echo.item.last");
    case "lastOnes":
      return t("panel.placement.echo.item.lastOnes", { count: said.count });
    case "toTheLast":
      return t("panel.placement.echo.item.toTheLast", { from: said.from });
  }
}

function hereAlone(run: Run, t: Translate): string {
  return run.kind === "pages"
    ? t("panel.placement.echo.here.pages", { from: run.from, to: run.to })
    : t("panel.placement.echo.here.page", { page: run.page });
}

function listed(items: readonly Said[], t: Translate, locale: string): string {
  return new Intl.ListFormat(locale, { type: "conjunction" }).format(
    items.map((said) => inList(said, t)),
  );
}

/** El eco, redactado en el idioma de `locale`. */
export function sentenceOf(echo: PagesEcho, t: Translate, locale: string): string {
  if (echo.inThisDocument) {
    const [run] = echo.said;
    if (echo.said.length === 1 && run !== undefined) return hereAlone(run, t);
    return t("panel.placement.echo.here.list", { pages: listed(echo.said, t, locale) });
  }
  const [only] = echo.said;
  if (echo.said.length === 1 && only !== undefined) return alone(only, t);
  return t("panel.placement.echo.list", { pages: listed(echo.said, t, locale) });
}
