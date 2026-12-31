//! Si se ofrece iniciar una firma conjunta con el documento que hay delante y cómo se organizaría: firmando, con el nombre de la persona, o sin firmar.

import { useEffect, useState } from "react";
import type { DocumentFinding, PreviousSignature } from "../signing/previousSignatures";
import type { RoundSharing, RoundsBackend } from "./round";

/** El documento con el que se podría iniciar. */
export interface DocumentInFront {
  /** Su asa; `null`, el que se acaba de firmar. */
  document: string | null;
  name: string;
  /** Cuándo se acaba de firmar aquí. */
  signedAt: Date | null;
  signatures: readonly PreviousSignature[];
  findings: readonly DocumentFinding[];
}

/** Un documento con el que se puede iniciar. */
export interface RoundOffer extends DocumentInFront {
  /** El nombre de quien organiza firmando; `null`, si organiza sin firmar. */
  organizer: string | null;
  /** Lo que ocupa el PDF y lo que puede ocupar, en bytes. */
  bytes: number;
  largest: number;
}

/** La firma más reciente de quien organiza, con la fecha que declara. */
function ownDateIn(signatures: readonly PreviousSignature[], organizer: string): Date | null {
  const own = signatures.filter((signature) => signature.name === organizer).at(-1);
  return own?.signingDate ? new Date(own.signingDate.at) : null;
}

/** Lo que se ofrece, o `null`; `certificates` cambia cuando cambian los de la persona. */
export function useRoundOffer(
  rounds: RoundsBackend,
  inFront: DocumentInFront | null,
  certificates: unknown,
): RoundOffer | null {
  const [answer, setAnswer] = useState<{
    subject: string;
    sharing: RoundSharing | null;
  } | null>(null);
  const subject =
    inFront === null ? null : (inFront.document ?? `signed-at-${inFront.signedAt?.getTime()}`);
  const document = inFront?.document ?? null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: los certificados de la persona deciden cuál es su firma.
  useEffect(() => {
    if (subject === null) return;
    let current = true;
    rounds
      .organizer(document)
      .catch(() => null)
      .then((sharing) => {
        if (current) setAnswer({ subject, sharing });
      });
    return () => {
      current = false;
    };
  }, [rounds, subject, document, certificates]);

  if (inFront === null || answer === null || answer.sharing === null) return null;
  if (answer.subject !== subject) return null;
  const { bytes, largest } = answer.sharing;
  const offered = { ...inFront, bytes, largest };
  if (answer.sharing.organizer.kind === "withoutSigning") return { ...offered, organizer: null };
  const { name: organizer } = answer.sharing.organizer;
  return {
    ...offered,
    organizer,
    signedAt: inFront.signedAt ?? ownDateIn(inFront.signatures, organizer),
  };
}
