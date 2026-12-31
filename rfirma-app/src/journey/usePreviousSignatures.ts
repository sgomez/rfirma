//! El informe de firmas previas del documento activo, pedido al abrir o cargar.

import { useEffect, useState } from "react";
import type { SigningBackend } from "../signing/flow";
import {
  NO_PREVIOUS_SIGNATURES,
  type PreviousSignaturesReport,
} from "../signing/previousSignatures";

/** El informe y si ya es el leído del documento que hay delante. */
interface ReadReport {
  report: PreviousSignaturesReport;
  read: boolean;
}

/**
 * Las firmas que ya trae el documento activo, pedidas al abrir o cargar el
 * documento: no se vuelven a pedir al elegir certificado.
 *
 * Un fallo al pedirlas no es una puerta: el aviso simplemente no se monta, y
 * el resto del panel sigue funcionando igual que con un PDF sin firmas.
 */
export function usePreviousSignatures(
  signer: SigningBackend,
  activeDocumentId: string | null,
): ReadReport {
  const [answer, setAnswer] = useState<{ id: string; report: PreviousSignaturesReport } | null>(
    null,
  );

  useEffect(() => {
    setAnswer(null);
    if (activeDocumentId === null) {
      return;
    }
    let current = true;
    void signer
      .previousSignatures(activeDocumentId)
      .then((found) => {
        if (current) setAnswer({ id: activeDocumentId, report: found });
      })
      .catch(() => {
        if (current) setAnswer({ id: activeDocumentId, report: NO_PREVIOUS_SIGNATURES });
      });
    return () => {
      current = false;
    };
  }, [signer, activeDocumentId]);

  return answer !== null && answer.id === activeDocumentId
    ? { report: answer.report, read: true }
    : { report: NO_PREVIOUS_SIGNATURES, read: false };
}
