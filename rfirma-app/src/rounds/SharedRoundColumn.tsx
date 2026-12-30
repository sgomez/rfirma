//! La columna izquierda de un documento compartido que se ha abierto con su enlace: quién firma, quién es la persona y lo que se espera.

import type { ReactNode } from "react";
import { RoundColumn } from "./RoundColumn";
import { RoundSigningProgress, SomeoneIsSigning } from "./RoundWaiting";
import { asksWho, canSayWho, meIn, type RoundInHand, rivalIn, signingDateOf } from "./roundInHand";

interface SharedRoundColumnProps {
  inHand: RoundInHand;
  onChoose: (signer: number) => void;
  onNotMe: () => void;
  onStopWaiting: () => void;
  /** Lo que solo tiene quien organiza: junto al encabezado y al pie. */
  owner?: { action: ReactNode; foot: ReactNode };
}

export function SharedRoundColumn({
  inHand,
  onChoose,
  onNotMe,
  onStopWaiting,
  owner,
}: SharedRoundColumnProps) {
  const { round, life, step, cancelling } = inHand;
  const asking = asksWho(inHand);
  const correctable = canSayWho(inHand);
  const me = meIn(inHand);
  const rival = rivalIn(inHand);
  const people = round.signers.map(({ name, state }, position) => ({
    name,
    state,
    signedAt: signingDateOf(round, position),
    you: position === me,
    onNotMe: correctable && position === me ? onNotMe : undefined,
    onChoose: asking && state === "pending" ? () => onChoose(position) : undefined,
  }));
  return (
    <RoundColumn
      people={people}
      expiresAt={round.expiresAt}
      life={life}
      asking={asking}
      action={step === null ? owner?.action : null}
      waiting={
        step !== null ? (
          <RoundSigningProgress step={step} cancelling={cancelling} onCancel={onStopWaiting} />
        ) : rival !== null ? (
          <SomeoneIsSigning name={rival.name} />
        ) : null
      }
    >
      {owner?.foot}
    </RoundColumn>
  );
}
