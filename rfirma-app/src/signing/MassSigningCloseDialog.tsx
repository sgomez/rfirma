//! La pregunta «¿Detenerla y cerrar?» al cerrar la pestaña o la ventana con la Firma en lote en marcha.

import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Row } from "../design-system/Row";
import "./MassSigningCloseDialog.css";

interface MassSigningCloseDialogProps {
  onStopAndClose: () => void;
  onKeepSigning: () => void;
}

/** El diálogo de cerrar firmando (docs/design/firma-en-lote.md § Firmando). */
export function MassSigningCloseDialog({
  onStopAndClose,
  onKeepSigning,
}: MassSigningCloseDialogProps) {
  const { t } = useTranslation();
  const confirm = useRef<HTMLButtonElement>(null);
  return (
    <Dialog
      label={t("massSigning.close.question")}
      onClose={onKeepSigning}
      primary={confirm}
      className="mass-close-dialog"
    >
      <p className="rf-body">{t("massSigning.close.question")}</p>
      <Row className="mass-close-dialog__actions">
        <Button variant="ghost" onClick={onKeepSigning}>
          {t("massSigning.close.keep")}
        </Button>
        <Button variant="primary" ref={confirm} onClick={onStopAndClose}>
          {t("massSigning.close.confirm")}
        </Button>
      </Row>
    </Dialog>
  );
}
