//! El diálogo «Enlace creado»: hasta cuándo se puede firmar y las dos formas de mandar el mensaje.

import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Icon } from "../design-system/icons";
import { Row } from "../design-system/Row";
import { lastDay } from "./dates";
import { RoundTrouble } from "./RoundTrouble";
import "./RoundColumn.css";

interface RoundCreatedDialogProps {
  expiresAt: number;
  copied: boolean;
  mailNotOpened: boolean;
  onCopy: () => void;
  onMail: () => void;
  onClose: () => void;
}

export function RoundCreatedDialog({
  expiresAt,
  copied,
  mailNotOpened,
  onCopy,
  onMail,
  onClose,
}: RoundCreatedDialogProps) {
  const { t, i18n } = useTranslation();
  const copy = useRef<HTMLButtonElement>(null);
  return (
    <Dialog label={t("rounds.created")} className="round-dialog" primary={copy} onClose={onClose}>
      <Row as="span" gap="xs">
        <Icon name="success" size={20} />
        <span className="rf-title">{t("rounds.created")}</span>
      </Row>
      <span className="rf-body">
        {t("rounds.sendIt", { date: lastDay(expiresAt, i18n.language) })}
      </span>
      {mailNotOpened && <RoundTrouble>{t("rounds.mailNotOpened")}</RoundTrouble>}
      <div className="round-actions">
        <Button variant="ghost" onClick={onClose}>
          {t("actions.close")}
        </Button>
        <Button variant="secondary" onClick={onMail}>
          {t("rounds.sendByMail")}
        </Button>
        <Button variant="primary" ref={copy} onClick={onCopy}>
          <Icon name={copied ? "done" : "copy"} />
          {copied ? t("rounds.copied") : t("rounds.copyMessage")}
        </Button>
      </div>
    </Dialog>
  );
}
