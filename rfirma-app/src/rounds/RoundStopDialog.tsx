//! La confirmación de «Dejar de compartir», que dice qué se pierde.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import type { NamedFailure } from "../errors/classify";
import { errorText } from "../errors/errorMessage";
import { RoundTrouble } from "./RoundTrouble";
import "./RoundColumn.css";

/** A la espera de la respuesta, de Google en el navegador o del borrado en Drive. */
export type StopStage = "asking" | "google" | "stopping";

interface RoundStopDialogProps {
  /** Si ya han firmado todos. */
  complete: boolean;
  stage: StopStage;
  failure: NamedFailure | null;
  onConfirm: () => void;
  onBack: () => void;
}

export function RoundStopDialog({
  complete,
  stage,
  failure,
  onConfirm,
  onBack,
}: RoundStopDialogProps) {
  const { t } = useTranslation();
  const trouble = failure && errorText(failure.situation, t);
  return (
    <Dialog
      label={t("rounds.stop.question")}
      role="alertdialog"
      className="round-dialog round-dialog--narrow"
      onClose={stage === "stopping" ? undefined : onBack}
    >
      <span className="rf-title">{t("rounds.stop.question")}</span>
      <span className="rf-body">
        {complete ? t("rounds.stop.losesThePdf") : t("rounds.stop.losesTheSignatures")}
      </span>
      {trouble && (
        <RoundTrouble>
          {trouble.body === undefined ? `${trouble.title}.` : `${trouble.title}. ${trouble.body}`}
        </RoundTrouble>
      )}
      <div className="round-actions">
        <Button variant="ghost" disabled={stage === "stopping"} onClick={onBack}>
          {t("actions.back")}
        </Button>
        <Button variant="primary" disabled={stage !== "asking"} onClick={onConfirm}>
          {t("rounds.stop.confirm")}
        </Button>
      </div>
    </Dialog>
  );
}
