//! La columna izquierda de un documento recién compartido: cuántas firmas van, hasta cuándo, cada persona y, al pie, el mensaje.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { type PersonInColumn, RoundColumn } from "./RoundColumn";
import { RoundTrouble } from "./RoundTrouble";

interface RoundSharedColumnProps {
  organizer: string;
  signedAt: Date | null;
  guests: readonly string[];
  /** Hasta cuándo se puede firmar, en segundos desde 1970. */
  expiresAt: number;
  copied: boolean;
  mailNotOpened: boolean;
  onCopy: () => void;
  onMail: () => void;
}

export function RoundSharedColumn({
  organizer,
  signedAt,
  guests,
  expiresAt,
  copied,
  mailNotOpened,
  onCopy,
  onMail,
}: RoundSharedColumnProps) {
  const { t } = useTranslation();
  const people: PersonInColumn[] = [
    { name: organizer, you: true, state: "signed", signedAt },
    ...guests.map((name) => ({ name, state: "pending" as const, signedAt: null })),
  ];
  return (
    <RoundColumn people={people} expiresAt={expiresAt}>
      {mailNotOpened && <RoundTrouble>{t("rounds.mailNotOpened")}</RoundTrouble>}
      <Button variant={copied ? "secondary" : "primary"} onClick={onCopy}>
        <Icon name={copied ? "done" : "copy"} />
        {copied ? t("rounds.copied") : t("rounds.copyMessageWithLink")}
      </Button>
      <Button variant="secondary" onClick={onMail}>
        {t("rounds.sendByMail")}
      </Button>
    </RoundColumn>
  );
}
