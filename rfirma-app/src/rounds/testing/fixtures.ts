//! El documento, las personas y los momentos de una firma conjunta que se inicia o que llega con un enlace, para sus historias. Sin React.

import { fn } from "storybook/test";
import type { NamedFailure } from "../../errors/classify";
import { aReport, aSignatureBy, PERSONAL_CERTIFICATE } from "../../signing/testing/storyReports";
import type { Asked } from "../freshness";
import { fieldsOf } from "../names";
import type { RoundFreshnessProps } from "../RoundFreshness";
import type { CreatedRound, RoundSigner, SharedRound } from "../round";
import { openedAs, type RoundInHand } from "../roundInHand";
import type { PastedLink, PastedStage } from "../usePastedLink";
import type { RoundOffer } from "../useRoundOffer";
import type { RoundStage, StartedRound } from "../useStartingRound";

export const STORY_DOCUMENT = "Contrato de arrendamiento.pdf";
export const STORY_SIGNED_DOCUMENT = "Contrato de arrendamiento-firmado.pdf";
export const STORY_GUESTS: readonly string[] = ["Ana Ruiz", "Ana Ferrer", "Luis Peña"];

const ORGANIZER = "SOLER GIL MARTA";

/** Hoy a las 10:32, para que se vea la hora y no la fecha. */
export const STORY_SIGNED_AT = new Date();
STORY_SIGNED_AT.setHours(10, 32, 0, 0);

export const STORY_CERTIFICATE = {
  ...PERSONAL_CERTIFICATE,
  holderName: ORGANIZER,
  stampedSigner: ORGANIZER,
  givenName: "Marta",
  surname: "Soler Gil",
};

export const STORY_OWN_SIGNATURE = aSignatureBy(STORY_CERTIFICATE, {
  name: ORGANIZER,
  signingDate: { kind: "declared", at: STORY_SIGNED_AT.toISOString() },
});

export const STORY_LARGEST = 25 * 1024 * 1024;

const STORY_OFFER: RoundOffer = {
  document: null,
  name: STORY_SIGNED_DOCUMENT,
  organizer: ORGANIZER,
  signedAt: STORY_SIGNED_AT,
  signatures: [STORY_OWN_SIGNATURE],
  findings: [],
  bytes: 2_400_000,
  largest: STORY_LARGEST,
};

const STORY_UNSIGNED_OFFER: RoundOffer = {
  document: STORY_DOCUMENT,
  name: STORY_DOCUMENT,
  organizer: null,
  signedAt: null,
  signatures: [],
  findings: [],
  bytes: 2_400_000,
  largest: STORY_LARGEST,
};

export const STORY_LINK = "rfirma://ronda/1rFk3Zq8LmN0pQ2sT4uV6wX8yZ0aB2cD4#k7Qm2xV9pL4tR8wZ1nB6cA";

const STORY_ROUND: CreatedRound = {
  link: STORY_LINK,
  expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
};

const STORY_UPDATED_AT = new Date(STORY_SIGNED_AT);
STORY_UPDATED_AT.setHours(11, 4);

/** La franja de lo que se actualizó a las 11:04; con `daysLater`, vista ese otro día. */
export function aStoryFreshness(asked: Asked = null, daysLater = 0): RoundFreshnessProps {
  const now = new Date(STORY_UPDATED_AT);
  now.setDate(now.getDate() + daysLater);
  return { freshness: { at: STORY_UPDATED_AT, asked }, now, onUpdate: fn() };
}

export const STORY_CREATED: RoundStage = {
  kind: "created",
  round: STORY_ROUND,
  freshness: { at: STORY_UPDATED_AT, asked: null },
};

function aFailure(situation: NamedFailure["situation"]): NamedFailure {
  return { situation, detail: situation, attemptsLeft: null };
}

export function aFailedStage(situation: NamedFailure["situation"]): RoundStage {
  return { kind: "failed", failure: aFailure(situation) };
}

export function aStartedUnsignedRound(
  names: readonly string[] = [],
  stage?: RoundStage,
): StartedRound {
  return { ...aStartedRound(names, stage), source: STORY_UNSIGNED_OFFER };
}

export function aStartedRound(
  names: readonly string[] = [],
  stage: RoundStage = { kind: "writing" },
): StartedRound {
  return {
    source: STORY_OFFER,
    fields: fieldsOf(names),
    stage,
    announcing: stage.kind === "created",
    copied: false,
    mailNotOpened: false,
  };
}

const LUIS_SIGNED_AT = new Date(STORY_SIGNED_AT);
LUIS_SIGNED_AT.setHours(10, 58);

/** Lo que se abre con el enlace: han firmado quien organiza y otra persona, y faltan dos. */
export const STORY_SHARED: SharedRound = {
  id: "contrato",
  documentName: STORY_DOCUMENT,
  signers: [
    { name: "Marta Soler", organizer: true, state: "signed", signature: 0 },
    { name: "Ana Ruiz", organizer: false, state: "pending", signature: null },
    { name: "Ana Ferrer", organizer: false, state: "pending", signature: null },
    { name: "Luis Peña", organizer: false, state: "signed", signature: 1 },
  ],
  expiresAt: STORY_ROUND.expiresAt,
  expired: false,
  signatures: aReport([
    STORY_OWN_SIGNATURE,
    aSignatureBy(PERSONAL_CERTIFICATE, {
      name: "PEÑA GIL LUIS",
      certificateSerialNumber: "2",
      signingDate: { kind: "declared", at: LUIS_SIGNED_AT.toISOString() },
    }),
  ]),
};

/** El certificado de Ana Ruiz. */
export const STORY_GUEST_CERTIFICATE = {
  ...PERSONAL_CERTIFICATE,
  holderName: "RUIZ GIL ANA",
  stampedSigner: "RUIZ GIL ANA",
  givenName: "Ana",
  surname: "Ruiz Gil",
  certificateSerialNumber: "3",
};

/** El de quien está en la lista por su apodo, que no lleva su certificado. */
export const STORY_NICKNAMED_CERTIFICATE = {
  ...PERSONAL_CERTIFICATE,
  holderName: "VIDAL GIL MARIA CONCEPCION",
  stampedSigner: "VIDAL GIL MARIA CONCEPCION",
  givenName: "María Concepción",
  surname: "Vidal Gil",
  certificateSerialNumber: "4",
};

/** El documento compartido abierto por esa persona, la segunda si no se dice otra; `null`, si no se sabe quién es. */
export function aRoundInHand(
  overrides: Partial<RoundInHand> = {},
  signer: number | null = 1,
): RoundInHand {
  const round = overrides.round ?? STORY_SHARED;
  return {
    ...openedAs(round, undefined),
    identified: {
      certificate: PERSONAL_CERTIFICATE.id,
      chosen: null,
      round,
      signer,
      signs: true,
      signed: signer !== null && round.signers[signer]?.state === "signed",
    },
    ...overrides,
  };
}

function withSigner(position: number, change: Partial<RoundSigner>): SharedRound {
  return {
    ...STORY_SHARED,
    signers: STORY_SHARED.signers.map((each, at) =>
      at === position ? { ...each, ...change } : each,
    ),
  };
}

/** Luis Peña está firmando. */
export const STORY_BUSY = withSigner(3, { state: "signing", signature: null });

/** Una de las personas está escrita por su apodo. */
export const STORY_NICKNAMED = withSigner(1, { name: "Conchi Vidal" });

/** Solo falta Ana Ruiz. */
export const STORY_ONLY_ONE_LEFT = withSigner(2, { state: "signed" });

const ANA_SIGNED_AT = new Date(STORY_SIGNED_AT);
ANA_SIGNED_AT.setHours(11, 20);

/** Ana Ruiz ha firmado y falta una persona. */
export const STORY_SIGNED_BY_GUEST: SharedRound = {
  ...withSigner(1, { state: "signed", signature: 2 }),
  signatures: aReport([
    ...STORY_SHARED.signatures.signatures,
    aSignatureBy(STORY_GUEST_CERTIFICATE, {
      name: "RUIZ GIL ANA",
      signingDate: { kind: "declared", at: ANA_SIGNED_AT.toISOString() },
    }),
  ]),
};

/** Lo pegado en «Abrir enlace», parado en ese momento. */
export function aPastedLink(text = "", situation?: NamedFailure["situation"]): PastedLink {
  const stage: PastedStage =
    situation === undefined
      ? { kind: "writing" }
      : { kind: "failed", failure: aFailure(situation) };
  return { text, stage, write: fn(), retry: fn() };
}

/** Han firmado todos. */
export const STORY_COMPLETE: SharedRound = {
  ...STORY_SHARED,
  signers: STORY_SHARED.signers.map((each) => ({ ...each, state: "signed" })),
};

/** Recién compartido: solo ha firmado quien organiza. */
export const STORY_JUST_SHARED: SharedRound = {
  ...withSigner(3, { state: "pending", signature: null }),
  signatures: aReport([STORY_OWN_SIGNATURE]),
};

const STORY_GUESTS_ONLY: readonly RoundSigner[] = STORY_GUESTS.map((name) => ({
  name,
  organizer: false,
  state: "pending",
  signature: null,
}));

/** La que quien organiza no firma, sin ninguna firma todavía. */
export const STORY_UNSIGNED: SharedRound = {
  ...STORY_SHARED,
  documentName: STORY_DOCUMENT,
  signers: STORY_GUESTS_ONLY,
  signatures: aReport([]),
};

/** La misma, con una de las tres firmas. */
export const STORY_UNSIGNED_HALF: SharedRound = {
  ...STORY_UNSIGNED,
  signers: STORY_GUESTS_ONLY.map((each, at) =>
    at === 2 ? { ...each, state: "signed", signature: 0 } : each,
  ),
  signatures: aReport(STORY_SHARED.signatures.signatures.slice(1)),
};

/** La misma, con todas. */
export const STORY_UNSIGNED_COMPLETE: SharedRound = {
  ...STORY_UNSIGNED_HALF,
  signers: STORY_GUESTS_ONLY.map((each) => ({ ...each, state: "signed" })),
};

/** Con diez personas. */
export const STORY_CROWDED: SharedRound = {
  ...STORY_SHARED,
  signers: [
    ...STORY_SHARED.signers,
    ...["Carmen Vidal", "Iker Otxoa", "Nuria Castro", "Pau Ribas", "Sara Lema", "Hugo Marín"].map(
      (name): RoundSigner => ({ name, organizer: false, state: "pending", signature: null }),
    ),
  ],
};
