//! La pregunta al cerrar la pestaña o la ventana mientras se firma un documento compartido: cancelar, si aún se espera el turno, o cerrar al terminar.

import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import type { RoundSigningStep } from "./round";
import "./RoundColumn.css";

interface RoundCloseDialogProps {
  step: RoundSigningStep;
  onClose: () => void;
  onKeepSigning: () => void;
}

export function RoundCloseDialog({ step, onClose, onKeepSigning }: RoundCloseDialogProps) {
  const { t } = useTranslation();
  const confirm = useRef<HTMLButtonElement>(null);
  const waiting = step === "waitingForTurn";
  const question = waiting ? t("rounds.closing.waiting") : t("rounds.closing.signing");
  return (
    <Dialog
      label={question}
      onClose={onKeepSigning}
      primary={confirm}
      className="round-dialog round-dialog--narrow"
    >
      <p className="rf-body">{question}</p>
      <div className="round-actions">
        <Button variant="ghost" onClick={onKeepSigning}>
          {t("massSigning.close.keep")}
        </Button>
        <Button variant="primary" ref={confirm} onClick={onClose}>
          {waiting ? t("rounds.closing.cancelAndClose") : t("rounds.closing.closeWhenDone")}
        </Button>
      </div>
    </Dialog>
  );
}
