//! Las entradas de la sintaxis de páginas (`3`, `1-3`, `-1`, `-3--1`), con las negativas contadas desde el final, y su resolución contra un documento sin recortar nada. Sin React.

/** Una página contada desde el principio o, negativa, desde el final. */
interface PageNumber {
  page: number;
  fromEnd: boolean;
}

/** Una entrada tal como se escribió: un número suelto o un rango cerrado. */
export interface PageSpan {
  written: string;
  first: PageNumber;
  last: PageNumber;
}

const ENTRY = /^(-?\d+)(?:-(-?\d+))?$/;

function numberOf(text: string): PageNumber {
  return text.startsWith("-")
    ? { page: Number(text.slice(1)), fromEnd: true }
    : { page: Number(text), fromEnd: false };
}

/** La entrada, o `null` si no está escrita en la sintaxis de páginas. */
export function spanOf(written: string): PageSpan | null {
  const matched = ENTRY.exec(written);
  if (matched === null || matched[1] === undefined) return null;
  const first = numberOf(matched[1]);
  const last = matched[2] === undefined ? first : numberOf(matched[2]);
  return { written, first, last };
}

/** Las entradas separadas por comas, o `null` si alguna no está escrita en la sintaxis. */
export function spansOf(text: string): PageSpan[] | null {
  const spans: PageSpan[] = [];
  for (const raw of text.split(",")) {
    const span = spanOf(raw.trim());
    if (span === null) return null;
    spans.push(span);
  }
  return spans;
}

/** ¿Alguno de sus extremos se cuenta desde el final? */
export function countsFromEnd(span: PageSpan): boolean {
  return span.first.fromEnd || span.last.fromEnd;
}

function pageIn(number: PageNumber, pageCount: number): number | null {
  if (number.page < 1 || number.page > pageCount) return null;
  return number.fromEnd ? pageCount + 1 - number.page : number.page;
}

/** Las páginas de la entrada en un documento de `pageCount`, o `null` si no caben enteras o van al revés. */
export function pagesIn(span: PageSpan, pageCount: number): number[] | null {
  const first = pageIn(span.first, pageCount);
  const last = pageIn(span.last, pageCount);
  if (first === null || last === null || first > last) return null;
  return Array.from({ length: last - first + 1 }, (_, index) => first + index);
}

/** Las páginas, ordenadas y sin repetir, en forma comprimida: `3,10-11,13-20`. */
export function compressed(pages: readonly number[]): string {
  const runs: string[] = [];
  let index = 0;
  while (index < pages.length) {
    const from = pages[index] as number;
    let to = from;
    while (index + 1 < pages.length && pages[index + 1] === to + 1) {
      index += 1;
      to = pages[index] as number;
    }
    runs.push(from === to ? `${from}` : `${from}-${to}`);
    index += 1;
  }
  return runs.join(",");
}
