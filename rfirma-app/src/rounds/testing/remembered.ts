//! Las firmas conjuntas de la lista que comparten las pruebas y las historias. Sin React.

import type { RememberedRound } from "../round";

export function aRememberedRound(
  documentName: string,
  extra: Partial<RememberedRound> = {},
): RememberedRound {
  return {
    id: `round-${documentName}`,
    documentName,
    status: "awaitsOthers",
    missing: 1,
    news: false,
    yours: false,
    ...extra,
  };
}

/** Una por estado, como las manda el backend: delante, la que espera a la persona. */
export const STORY_REMEMBERED: readonly RememberedRound[] = [
  aRememberedRound("Acta de la junta.pdf", { status: "awaitsYou", missing: 3 }),
  aRememberedRound("Contrato de arrendamiento.pdf", { id: "contrato", missing: 2, yours: true }),
  aRememberedRound("Presupuesto 2027.pdf", { status: "signedByAll", missing: 0 }),
  aRememberedRound("Convenio.pdf", { status: "expired", missing: 3 }),
  aRememberedRound("Anexo de obra.pdf", { status: "noLongerShared", missing: 4 }),
  aRememberedRound("Estatutos.pdf", { status: "noLongerShared", missing: 2, yours: true }),
];
