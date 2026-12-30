//! Las dos formas de mandar el mensaje, al pie de la columna de quien organiza.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { RoundTrouble } from "./RoundTrouble";

interface RoundShareFootProps {
  /** Si copiar el mensaje es lo siguiente que toca. */
  leads: boolean;
  copied: boolean;
  mailNotOpened: boolean;
  onCopy: () => void;
  onMail: () => void;
}

export function RoundShareFoot({
  leads,
  copied,
  mailNotOpened,
  onCopy,
  onMail,
}: RoundShareFootProps) {
  const { t } = useTranslation();
  return (
    <>
      {mailNotOpened && <RoundTrouble>{t("rounds.mailNotOpened")}</RoundTrouble>}
      <Button variant={leads && !copied ? "primary" : "secondary"} onClick={onCopy}>
        <Icon name={copied ? "done" : "copy"} />
        {copied ? t("rounds.copied") : t("rounds.copyMessageWithLink")}
      </Button>
      <Button variant="secondary" onClick={onMail}>
        {t("rounds.sendByMail")}
      </Button>
    </>
  );
}
