//! Qué enseña la columna derecha de las firmas de un documento: el acuse de lo recién firmado o la lectura de las que ya traía.

import type { SigningJourney } from "./journey/useSigningJourney";
import type { useSignatureReading } from "./signing/useSignatureReading";

export function signaturesMomentOf(
  acknowledgement: SigningJourney["acknowledgement"],
  reading: ReturnType<typeof useSignatureReading>["reading"],
) {
  const acknowledged = acknowledgement && {
    kind: "acknowledgement" as const,
    signedAt: acknowledgement.signedAt,
    signatures: acknowledgement.signatures,
    findings: acknowledgement.findings,
    onChangeDestination: () => void acknowledgement.changeDestination(),
  };
  const read = reading && { kind: "reading" as const, state: reading, signable: reading.signable };
  return { shown: acknowledgement ?? reading, moment: acknowledged ?? read };
}
