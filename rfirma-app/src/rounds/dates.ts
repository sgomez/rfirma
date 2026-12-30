//! Las fechas de la firma conjunta, en el idioma de la ventana. Sin React.

import { formatSignedTime } from "../signing/signedAt";

export function isSameDay(one: Date, other: Date): boolean {
  return one.toDateString() === other.toDateString();
}

export function isToday(instant: Date): boolean {
  return isSameDay(instant, new Date());
}

/** La hora si fue hoy y, si no, la fecha. */
export function whenSigned(instant: Date, locale: string): string {
  if (isToday(instant)) return formatSignedTime(instant, locale);
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(instant);
}

/** El día y el mes, como «29 dic». */
export function shortDay(instant: Date, locale: string): string {
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" }).format(instant);
}

/** El día hasta el que se puede firmar, como «5 de enero». */
export function lastDay(expiresAt: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "long" }).format(
    new Date(expiresAt * 1000),
  );
}
