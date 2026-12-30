//! La fila de una persona en la columna izquierda de una firma conjunta, con cómo va su firma.

import { useTranslation } from "react-i18next";
import { Icon } from "../design-system/icons";
import { whenSigned } from "./dates";

interface RoundPersonProps {
  name: string;
  you?: boolean;
  signed: boolean;
  signedAt?: Date | null;
}

export function RoundPerson({ name, you = false, signed, signedAt = null }: RoundPersonProps) {
  const { t, i18n } = useTranslation();
  const state = !signed
    ? t("rounds.unsigned")
    : signedAt === null
      ? t("rounds.signed")
      : t("rounds.signedWhen", { when: whenSigned(signedAt, i18n.language) });
  return (
    <div className={you ? "round-person round-person--you" : "round-person"}>
      <span className="round-person__mark" aria-hidden="true">
        {signed ? <Icon name="success" size={16} /> : <span className="round-person__pending" />}
      </span>
      <span className="round-person__text">
        <span className="rf-body round-person__name" title={name}>
          {you ? t("rounds.you", { name }) : name}
        </span>
        <span className="rf-caption rf-text-muted">{state}</span>
      </span>
    </div>
  );
}
