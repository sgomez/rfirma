//! La columna derecha de un documento compartido: las firmas que lleva o, si ha caducado o han dejado de compartirlo, que ya no se puede firmar.

import { useTranslation } from "react-i18next";
import { Admonition } from "../design-system/Admonition";
import { SignedDocumentPanel } from "../signing/SignaturesPanel";
import type { RoundLife } from "./RoundColumn";
import type { SharedRound } from "./round";

export function SharedRoundPanel({ round, life }: { round: SharedRound; life: RoundLife }) {
  const { t } = useTranslation();
  const complete = round.signers.every(({ state }) => state === "signed");
  if (life !== "open" && !complete)
    return (
      <div className="panel">
        <div className="panel__scroll">
          <Admonition tone="error" title={t("rounds.closed")}>
            {t("rounds.askForNewLink")}
          </Admonition>
        </div>
      </div>
    );
  const { signatures, findings } = round.signatures;
  return <SignedDocumentPanel signedAt={null} signatures={signatures} findings={findings} />;
}
