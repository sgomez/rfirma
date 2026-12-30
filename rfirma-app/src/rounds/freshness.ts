//! De cuándo es lo que se ve de una firma conjunta y cómo ha ido la última vez que la persona pidió actualizarla. Sin React.

import type { CheckOutcome, CheckTrouble } from "./round";

/** Da la hora del equipo. */
export type Clock = () => Date;

/** Lo que ha pasado con lo que la persona ha pedido; `null`, si no ha pedido nada o ya no viene al caso. */
export type Asked = "updating" | "updated" | CheckTrouble | null;

export interface Freshness {
  /** La última vez que se consultó o se leyó bien, con la hora del equipo. */
  at: Date;
  asked: Asked;
}

/** Se ha sabido cómo va sin que la persona lo haya pedido. */
export function knownAt(was: Freshness | undefined, at: Date): Freshness {
  if (was?.asked === "updating") return { at, asked: "updating" };
  // Quitarlo sin que cambie lo que se lee callaría a un lector de pantalla a medio anuncio.
  const isStillTold = was?.asked === "updated" && isSameMinute(was.at, at);
  return { at, asked: isStillTold ? "updated" : null };
}

/** Ha acabado lo que la persona había pedido. */
export function answeredWith(was: Freshness, outcome: CheckOutcome, now: Date): Freshness {
  return outcome === "checked" ? { at: now, asked: "updated" } : { at: was.at, asked: outcome };
}

function isSameMinute(one: Date, other: Date): boolean {
  return Math.floor(one.getTime() / 60_000) === Math.floor(other.getTime() / 60_000);
}
