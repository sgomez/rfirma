//! Un documento compartido abierto en la ventana: quién es la persona, por dónde va su firma y en qué ha quedado. Sin React.

import type { NamedFailure } from "../errors/classify";
import type { RoundLife } from "./RoundColumn";
import type { RoundSigner, RoundSigningResult, RoundSigningStep, SharedRound } from "./round";

/** Quién es la persona, con lo que se tuvo en cuenta para saberlo. */
export interface Identified {
  /** `null`, si no hay ninguno elegido. */
  certificate: string | null;
  chosen: number | null;
  round: SharedRound;
  signer: number | null;
  signs: boolean;
  signed: boolean;
}

/** Lo que hay que contar de la última firma. */
export type RoundNotice =
  | { kind: "canSign" }
  | { kind: "notCounted"; why: "late" | "notArrived"; overtakenBy: string | null }
  | { kind: "offline" }
  | { kind: "inDoubt" }
  | { kind: "failed"; failure: NamedFailure };

export interface RoundInHand {
  round: SharedRound;
  life: RoundLife;
  /** Quién ha dicho la persona que es. */
  chosen: number | null;
  /** Al ir a firmar no se sabía quién era: se vuelve a preguntar. */
  asking: boolean;
  identified: Identified | null;
  /** Por dónde va su firma, si está firmando. */
  step: RoundSigningStep | null;
  /** Ha pedido dejar de esperar el turno, y todavía no está libre. */
  cancelling: boolean;
  notice: RoundNotice | null;
}

/** Lo recién abierto; de lo que ya se tenía queda lo que no se puede volver a saber. */
export function openedAs(round: SharedRound, was: RoundInHand | undefined): RoundInHand {
  const fresh = { ...readAs(round), step: null, cancelling: false, notice: null };
  if (was === undefined) return { ...fresh, chosen: null, asking: false, identified: null };
  if (was.step !== null || was.notice?.kind === "inDoubt") return { ...was, ...readAs(round) };
  return { ...was, ...fresh };
}

function readAs(round: SharedRound): Pick<RoundInHand, "round" | "life"> {
  return { round, life: round.expired ? "expired" : "open" };
}

export function signedCount({ signers }: SharedRound): number {
  return signers.filter(({ state }) => state === "signed").length;
}

export function isComplete(round: SharedRound): boolean {
  return signedCount(round) === round.signers.length;
}

/** Cuándo firmó la persona de esa posición, si su firma lo dice. */
export function signingDateOf(round: SharedRound, position: number): Date | null {
  const at = round.signers[position]?.signature ?? null;
  const own = at === null ? undefined : round.signatures.signatures[at];
  return own?.signingDate ? new Date(own.signingDate.at) : null;
}

/** Si el certificado con el que se ha reconocido a la persona es el de quien organiza. */
export function signedAsOrganizer({ identified, round }: RoundInHand): boolean {
  if (identified?.signed !== true || identified.signer === null) return false;
  return round.signers[identified.signer]?.organizer === true;
}

/** Si la persona la organiza sin firmar. */
export function doesNotSign({ identified }: RoundInHand): boolean {
  return identified?.signs === false;
}

/** Cuando nadie más que quien organiza, si firma, lo ha hecho. */
export function isNobodyElseSigned(round: SharedRound): boolean {
  return signedCount(round) <= round.signers.filter(({ organizer }) => organizer).length;
}

/** Quien organiza, si firma, ya lo ha hecho, sea cual sea el certificado que tenga delante. */
export function asOrganizer(inHand: RoundInHand): RoundInHand {
  const position = inHand.round.signers.findIndex(({ organizer }) => organizer);
  const signs = position !== -1;
  const { identified, chosen, round } = inHand;
  return {
    ...inHand,
    asking: false,
    identified: {
      certificate: identified?.certificate ?? null,
      chosen,
      round,
      signer: signs ? position : null,
      signs,
      signed: signs,
    },
  };
}

/** La posición de la persona, o `null` mientras no se sepa. */
export function meIn({ asking, identified, round }: RoundInHand): number | null {
  return asking && !isOnlyOneLeft(round) ? null : (identified?.signer ?? null);
}

/** Si solo falta una firma: entonces no se pregunta quién es la persona. */
export function isOnlyOneLeft(round: SharedRound): boolean {
  return signedCount(round) === round.signers.length - 1;
}

/** Si se sabe como quién firma, o solo puede ser una persona. */
export function isWhoSettled(inHand: RoundInHand): boolean {
  return doesNotSign(inHand) || isOnlyOneLeft(inHand.round) || meIn(inHand) !== null;
}

/** Las posiciones de quienes faltan por firmar y no están firmando. */
export function choicesIn({ signers }: SharedRound): number[] {
  return signers.flatMap(({ state }, position) => (state === "pending" ? [position] : []));
}

/** Quién es si no contesta el backend: lo elegido, si le falta firmar, o la única que falta. */
export function guessedIn({ signers }: SharedRound, chosen: number | null): number | null {
  const left = signers.flatMap(({ state }, position) => (state === "signed" ? [] : [position]));
  if (chosen !== null && left.includes(chosen)) return chosen;
  return left.length === 1 ? (left[0] ?? null) : null;
}

export function hasSigned({ identified }: RoundInHand): boolean {
  return identified?.signed === true;
}

export function isInDoubt({ life, notice }: RoundInHand): boolean {
  return notice?.kind === "inDoubt" && life !== "noLongerShared";
}

/** Si a la persona le falta firmar y todavía puede. */
function canStillSign(inHand: RoundInHand): boolean {
  const { life, round } = inHand;
  const isDone = isComplete(round) || hasSigned(inHand) || doesNotSign(inHand);
  return life === "open" && !isDone && !isInDoubt(inHand);
}

/** Si delante está el panel de firma: antes de firmar y mientras se firma. */
export function offersToSign(inHand: RoundInHand): boolean {
  return inHand.step !== null || canStillSign(inHand);
}

/** Quien está firmando y hace esperar. */
export function rivalIn(inHand: RoundInHand): RoundSigner | null {
  if (!canStillSign(inHand) || inHand.step !== null) return null;
  return inHand.round.signers.find(({ state }) => state === "signing") ?? null;
}

/** Si queda algo que esperar de los demás, sin una firma a medias de nadie ni una propia en duda. */
export function awaitsNews(inHand: RoundInHand): boolean {
  const { life, round, step } = inHand;
  const isSettled = step === null && rivalIn(inHand) === null && !isInDoubt(inHand);
  return life === "open" && isSettled && !isComplete(round);
}

export function choosing(was: RoundInHand, signer: number): RoundInHand {
  const { identified } = was;
  return {
    ...was,
    chosen: signer,
    asking: false,
    identified: identified && { ...identified, signer, signed: false },
  };
}

export function identifiedAs(was: RoundInHand, identified: Identified): RoundInHand {
  return { ...was, identified, asking: was.asking && !identified.signed };
}

export function signingFrom(was: RoundInHand, step: RoundSigningStep): RoundInHand {
  return { ...was, step, cancelling: false, notice: null };
}

/** Tras contestar la firma o, con `checked`, la comprobación de la que no se sabía si había llegado. */
export function settledAs(
  was: RoundInHand,
  { outcome, round }: RoundSigningResult,
  checked: boolean,
): RoundInHand {
  const next = { ...was, ...readAs(round), step: null, cancelling: false, notice: null };
  switch (outcome) {
    case "signed":
      return { ...next, identified: was.identified && { ...was.identified, signed: true } };
    case "notCounted":
      return {
        ...next,
        identified: was.identified && { ...was.identified, signed: false },
        notice: notCounted(was, round, checked),
      };
    case "unknown":
      return { ...next, notice: { kind: "inDoubt" } };
    case "someoneElseIsSigning":
    case "cancelled":
      return next;
  }
}

function notCounted(was: RoundInHand, round: SharedRound, checked: boolean): RoundNotice {
  const me = meIn(was);
  const overtaker = round.signers.find(
    ({ state }, position) =>
      state === "signed" && position !== me && was.round.signers[position]?.state !== "signed",
  );
  const late = overtaker !== undefined || !checked;
  return {
    kind: "notCounted",
    why: late ? "late" : "notArrived",
    overtakenBy: overtaker?.name ?? null,
  };
}

export function failedAs(was: RoundInHand, failure: NamedFailure, checked: boolean): RoundInHand {
  const next = { ...was, step: null, cancelling: false, notice: null };
  if (failure.situation === "roundLinkGone") return { ...next, life: "noLongerShared" };
  if (checked) return { ...next, notice: { kind: "inDoubt" } };
  switch (failure.situation) {
    case "userCancelled":
      return next;
    case "driveUnreachable":
      return { ...next, notice: { kind: "offline" } };
    case "roundExpired":
      return { ...next, life: "expired" };
    case "roundWhoIsSigning":
      return { ...next, asking: true };
    default:
      return { ...next, notice: { kind: "failed", failure } };
  }
}

/** Tras volver a leerlo, sin que la persona haya hecho nada. */
export function lookedAtAgain(was: RoundInHand, round: SharedRound): RoundInHand {
  if (was.step !== null || isInDoubt(was)) return was;
  const next = { ...was, ...readAs(round) };
  const isFreeNow = rivalIn(was) !== null && rivalIn(next) === null && canStillSign(next);
  return isFreeNow ? { ...next, notice: { kind: "canSign" } } : next;
}
