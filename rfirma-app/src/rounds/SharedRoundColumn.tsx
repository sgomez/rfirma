//! La columna izquierda de un documento compartido que se ha abierto con su enlace.

import { type PersonInColumn, RoundColumn, type RoundLife } from "./RoundColumn";
import type { RoundSigner, SharedRound } from "./round";

export function SharedRoundColumn({ round, life }: { round: SharedRound; life: RoundLife }) {
  const people = round.signers.map((signer) => personOf(signer, round));
  return <RoundColumn people={people} expiresAt={round.expiresAt} life={life} />;
}

function personOf({ name, state, signature }: RoundSigner, round: SharedRound): PersonInColumn {
  const own = signature === null ? undefined : round.signatures.signatures[signature];
  return { name, state, signedAt: own?.signingDate ? new Date(own.signingDate.at) : null };
}
