//! La columna derecha de la Firma en lote terminada: los tres recuentos y las dos salidas, abrir la carpeta de destino y firmar otros documentos.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import type { MassSigningReport } from "./massSigning";
import "./MassSigningResult.css";

interface MassSigningResultProps {
  report: MassSigningReport;
  onOpenFolder: () => void;
  onSignOthers: () => void;
  onRetry: () => void;
}

/** El resultado de la Firma en lote en el panel (docs/design/firma-en-lote.md § Resultado). */
export function MassSigningResult({
  report,
  onOpenFolder,
  onSignOthers,
  onRetry,
}: MassSigningResultProps) {
  const { t } = useTranslation();
  return (
    <div className="mass-result">
      <div className="mass-result__summary">
        <span className="rf-title">
          {t("massSigning.result.signed", {
            signed: report.signed,
            total: report.documents.length,
          })}
        </span>
        {report.unsigned > 0 && (
          <span className="rf-body">
            {t("massSigning.result.unsigned", { unsigned: report.unsigned })}
          </span>
        )}
        {report.withoutVisibleSignature > 0 && (
          <span className="rf-body">
            {t("massSigning.result.withoutVisible", { without: report.withoutVisibleSignature })}
          </span>
        )}
      </div>
      <div className="mass-result__exits">
        <Button variant="primary" onClick={onOpenFolder}>
          {t("massSigning.result.openFolder")}
        </Button>
        {report.unsigned > 0 && (
          <Button variant="ghost" onClick={onRetry}>
            {t("massSigning.result.retry", { count: report.unsigned })}
          </Button>
        )}
        <Button variant="ghost" onClick={onSignOthers}>
          {t("massSigning.result.another")}
        </Button>
      </div>
    </div>
  );
}
