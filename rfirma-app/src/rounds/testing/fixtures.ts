//! El documento, las personas y los momentos de una firma conjunta que se inicia, para sus historias. Sin React.

import type { NamedFailure } from "../../errors/classify";
import { aSignatureBy, PERSONAL_CERTIFICATE } from "../../signing/testing/storyReports";
import { fieldsOf } from "../names";
import type { CreatedRound } from "../round";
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

const STORY_OFFER: RoundOffer = {
  document: null,
  name: STORY_SIGNED_DOCUMENT,
  organizer: ORGANIZER,
  signedAt: STORY_SIGNED_AT,
  signatures: [STORY_OWN_SIGNATURE],
  findings: [],
};

const STORY_ROUND: CreatedRound = {
  link: "rfirma://ronda/1rFk3Zq8LmN0pQ2sT4uV6wX8yZ0aB2cD4#k7Qm2xV9pL4tR8wZ1nB6cA",
  expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
};

export const STORY_CREATED: RoundStage = { kind: "created", round: STORY_ROUND };

export function aFailedStage(situation: NamedFailure["situation"]): RoundStage {
  return { kind: "failed", failure: { situation, detail: situation, attemptsLeft: null } };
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
