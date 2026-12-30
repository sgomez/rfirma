//! La columna izquierda de un documento recién compartido: cuántas firmas van, hasta cuándo, cada persona y, al pie, el mensaje.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { lastDay } from "./dates";
import { RoundPerson } from "./RoundPerson";
import { RoundTrouble } from "./RoundTrouble";
import "../signing/MassSigningCenter.css";
import "./RoundColumn.css";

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
  const { t, i18n } = useTranslation();
  // Los nombres pueden repetirse: cada persona es su posición.
  const people = guests.map((name, position) => ({ id: `guest-${position}`, name }));
  return (
    <section className="mass-signing__list" aria-label={t("rounds.whoSigns")}>
      <div className="round-column__head">
        <span className="round-column__head-text">
          <span className="rf-title">
            {t("rounds.signedCount", { signed: 1, count: guests.length + 1 })}
          </span>
          <span className="rf-caption rf-text-muted">
            {t("rounds.until", { date: lastDay(expiresAt, i18n.language) })}
          </span>
        </span>
      </div>
      <div className="mass-signing__rows round-people">
        <ul aria-label={t("rounds.signers")}>
          <li>
            <RoundPerson name={organizer} you signed signedAt={signedAt} />
          </li>
          {people.map(({ id, name }) => (
            <li key={id}>
              <RoundPerson name={name} signed={false} />
            </li>
          ))}
        </ul>
      </div>
      <div className="round-column__foot">
        {mailNotOpened && <RoundTrouble>{t("rounds.mailNotOpened")}</RoundTrouble>}
        <Button variant={copied ? "secondary" : "primary"} onClick={onCopy}>
          <Icon name={copied ? "done" : "copy"} />
          {copied ? t("rounds.copied") : t("rounds.copyMessageWithLink")}
        </Button>
        <Button variant="secondary" onClick={onMail}>
          {t("rounds.sendByMail")}
        </Button>
      </div>
    </section>
  );
}
