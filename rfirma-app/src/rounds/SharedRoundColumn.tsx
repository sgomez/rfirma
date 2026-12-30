//! La columna izquierda de un documento compartido que se ha abierto con su enlace: cómo va, cuál es la persona y lo que se espera.

import type { ReactNode } from "react";
import { RoundColumn } from "./RoundColumn";
import { RoundFreshness, type RoundFreshnessProps } from "./RoundFreshness";
import { RoundSigningProgress, SomeoneIsSigning } from "./RoundWaiting";
import { awaitsNews, meIn, type RoundInHand, rivalIn, signingDateOf } from "./roundInHand";

interface SharedRoundColumnProps {
  inHand: RoundInHand;
  onStopWaiting: () => void;
  freshness: RoundFreshnessProps | null;
  /** Lo que solo tiene quien organiza: junto al encabezado y al pie. */
  owner?: { action: ReactNode; foot: ReactNode };
}

export function SharedRoundColumn({
  inHand,
  onStopWaiting,
  freshness,
  owner,
}: SharedRoundColumnProps) {
  const { round, life, step, cancelling } = inHand;
  const me = meIn(inHand);
  const rival = rivalIn(inHand);
  const people = round.signers.map(({ name, state }, position) => ({
    name,
    state,
    signedAt: signingDateOf(round, position),
    you: position === me,
  }));
  return (
    <RoundColumn
      people={people}
      expiresAt={round.expiresAt}
      life={life}
      action={step === null ? owner?.action : null}
      waiting={
        step !== null ? (
          <RoundSigningProgress step={step} cancelling={cancelling} onCancel={onStopWaiting} />
        ) : rival !== null ? (
          <SomeoneIsSigning name={rival.name} />
        ) : freshness !== null && awaitsNews(inHand) ? (
          <RoundFreshness {...freshness} />
        ) : null
      }
    >
      {owner?.foot}
    </RoundColumn>
  );
}
