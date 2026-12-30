//! La fila de una persona en la columna izquierda de una firma conjunta, con cómo va su firma.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { whenSigned } from "./dates";
import type { RoundSignerState } from "./round";

interface RoundPersonProps {
  name: string;
  you?: boolean;
  state: RoundSignerState;
  signedAt?: Date | null;
  /** Con ello la fila entera es el botón de decir que se es esa persona. */
  onChoose?: () => void;
  onNotMe?: () => void;
}

export function RoundPerson({
  name,
  you = false,
  state,
  signedAt = null,
  onChoose,
  onNotMe,
}: RoundPersonProps) {
  const { t } = useTranslation();
  const content = (
    <>
      <span className="round-person__mark" aria-hidden="true">
        <StateMark state={state} />
      </span>
      <span className="round-person__text">
        <span className="rf-body round-person__name" title={name}>
          {you ? t("rounds.you", { name }) : name}
        </span>
        <span className="rf-caption rf-text-muted">
          <StateText state={state} signedAt={signedAt} />
        </span>
      </span>
    </>
  );
  if (onChoose)
    return (
      <button type="button" className="round-person round-person--choice" onClick={onChoose}>
        {content}
      </button>
    );
  return (
    <div className={you ? "round-person round-person--you" : "round-person"}>
      {content}
      {onNotMe && (
        <Button variant="ghost" onClick={onNotMe}>
          {t("rounds.notMe")}
        </Button>
      )}
    </div>
  );
}

function StateMark({ state }: { state: RoundSignerState }) {
  switch (state) {
    case "signed":
      return <Icon name="success" size={16} />;
    case "signing":
      return <Icon name="loading" size={16} />;
    case "pending":
      return <span className="round-person__pending" />;
  }
}

function StateText({ state, signedAt }: { state: RoundSignerState; signedAt: Date | null }) {
  const { t, i18n } = useTranslation();
  switch (state) {
    case "signed":
      return signedAt === null
        ? t("rounds.signed")
        : t("rounds.signedWhen", { when: whenSigned(signedAt, i18n.language) });
    case "signing":
      return t("rounds.signing");
    case "pending":
      return t("rounds.unsigned");
  }
}
