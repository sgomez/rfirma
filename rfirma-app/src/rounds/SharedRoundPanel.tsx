//! La columna derecha de un documento compartido: el panel de firma, si a la persona le falta firmar, las firmas que lleva, la firma que no se sabe si ha llegado o que ya no se puede firmar.

import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Admonition } from "../design-system/Admonition";
import { Button } from "../design-system/Button";
import { SignedDocumentPanel } from "../signing/SignaturesPanel";
import { isToday } from "./dates";
import {
  doesNotSign,
  hasSigned,
  isComplete,
  isInDoubt,
  meIn,
  offersToSign,
  type RoundInHand,
  signingDateOf,
} from "./roundInHand";

interface SharedRoundPanelProps {
  inHand: RoundInHand;
  onCheck: () => void;
  /** El pie cuando han firmado todos. */
  whenComplete?: ReactNode;
  /** El panel de firma. */
  children: ReactNode;
}

export function SharedRoundPanel({
  inHand,
  onCheck,
  whenComplete,
  children,
}: SharedRoundPanelProps) {
  const { t } = useTranslation();
  const { round } = inHand;
  if (offersToSign(inHand)) return children;
  if (isInDoubt(inHand))
    return (
      <div className="panel">
        <div className="panel__scroll">
          <Admonition tone="warning" title={t("errors.messages.driveUnreachable.title")}>
            {t("rounds.inDoubt")}
          </Admonition>
        </div>
        <footer className="round-panel__foot">
          <Button variant="primary" onClick={onCheck}>
            {t("rounds.check")}
          </Button>
        </footer>
      </div>
    );
  if (!hasSigned(inHand) && !doesNotSign(inHand) && !isComplete(round))
    return (
      <div className="panel">
        <div className="panel__scroll">
          <Admonition tone="error" title={t("rounds.closed")}>
            {t("rounds.askForNewLink")}
          </Admonition>
        </div>
      </div>
    );
  const me = meIn(inHand);
  const signedAt = me !== null && hasSigned(inHand) ? signingDateOf(round, me) : null;
  const { signatures, findings } = round.signatures;
  return (
    <SignedDocumentPanel
      signedAt={signedAt !== null && isToday(signedAt) ? signedAt : null}
      signatures={signatures}
      findings={findings}
      footer={isComplete(round) && inHand.life !== "noLongerShared" ? whenComplete : null}
    />
  );
}
