//! El pie del panel cuando han firmado todos: guardar el PDF y, guardado, abrirlo.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import type { NamedFailure } from "../errors/classify";
import { errorText } from "../errors/errorMessage";
import { RoundTrouble } from "./RoundTrouble";
import type { SavedRound } from "./round";
import "./RoundColumn.css";

interface RoundSaveFootProps {
  saved: SavedRound | null;
  saving: boolean;
  failure: NamedFailure | null;
  onSave: () => void;
  onOpen: () => void;
}

export function RoundSaveFoot({ saved, saving, failure, onSave, onOpen }: RoundSaveFootProps) {
  const { t } = useTranslation();
  const trouble = failure && errorText(failure.situation, t);
  const folder = saved?.path?.split(/[\\/]/).at(-2);
  return (
    <footer className="round-panel__foot">
      {trouble && (
        <RoundTrouble>
          {trouble.body === undefined ? `${trouble.title}.` : `${trouble.title}. ${trouble.body}`}
        </RoundTrouble>
      )}
      {saved === null ? (
        <Button variant="primary" disabled={saving} onClick={onSave}>
          {t("rounds.saveSigned")}
        </Button>
      ) : (
        <>
          <span className="rf-body rf-text-muted" role="status">
            {folder ? t("rounds.savedIn", { folder }) : t("rounds.saved")}
          </span>
          <Button variant="primary" onClick={onOpen}>
            {t("panel.signed.openDocument")}
          </Button>
        </>
      )}
    </footer>
  );
}
