//! La columna izquierda de una firma conjunta: cuántas firmas van, hasta cuándo, cada persona y, si lo hay, el pie.

import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { lastDay } from "./dates";
import { RoundPerson } from "./RoundPerson";
import type { RoundSignerState } from "./round";
import "../signing/MassSigningCenter.css";
import "./RoundColumn.css";

/** Si se puede firmar todavía, ha caducado o han dejado de compartirlo. */
export type RoundLife = "open" | "expired" | "noLongerShared";

export interface PersonInColumn {
  name: string;
  you?: boolean;
  state: RoundSignerState;
  signedAt: Date | null;
  /** Decir que se es esta persona; sin ello no se pregunta. */
  onChoose?: () => void;
  /** Decir que no se es esta persona. */
  onNotMe?: () => void;
}

interface RoundColumnProps {
  people: readonly PersonInColumn[];
  /** Hasta cuándo se puede firmar, en segundos desde 1970. */
  expiresAt: number;
  life?: RoundLife;
  /** Lo que se está esperando, bajo el encabezado. */
  waiting?: ReactNode;
  /** Pregunta quién es la persona. */
  asking?: boolean;
  /** Junto al encabezado. */
  action?: ReactNode;
  /** El pie. */
  children?: ReactNode;
}

export function RoundColumn({
  people,
  expiresAt,
  life = "open",
  waiting,
  asking = false,
  action,
  children,
}: RoundColumnProps) {
  const { t } = useTranslation();
  const signed = people.filter(({ state }) => state === "signed").length;
  const complete = signed === people.length;
  // Los nombres pueden repetirse: cada persona es su posición.
  const rows = people.map((person, position) => ({ id: `person-${position}`, person }));
  return (
    <section className="mass-signing__list" aria-label={t("rounds.whoSigns")}>
      <div className="round-column__head">
        <span className="round-column__head-text">
          <span className="rf-title">
            {complete
              ? t("rounds.signedByAll")
              : t("rounds.signedCount", { signed, count: people.length })}
          </span>
          {!complete && (
            <span className="rf-caption rf-text-muted">
              <Deadline life={life} expiresAt={expiresAt} />
            </span>
          )}
        </span>
        {action}
      </div>
      {waiting}
      <div className="mass-signing__rows round-people">
        {asking && (
          <span className="rf-label round-people__ask" role="status">
            {t("rounds.whoAreYou")}
          </span>
        )}
        <ul aria-label={t("rounds.signers")}>
          {rows.map(({ id, person }) => (
            <li key={id}>
              <RoundPerson {...person} />
            </li>
          ))}
        </ul>
      </div>
      {children && <div className="round-column__foot">{children}</div>}
    </section>
  );
}

function Deadline({ life, expiresAt }: { life: RoundLife; expiresAt: number }) {
  const { t, i18n } = useTranslation();
  const date = lastDay(expiresAt, i18n.language);
  switch (life) {
    case "open":
      return t("rounds.until", { date });
    case "expired":
      return t("rounds.expiredOn", { date });
    case "noLongerShared":
      return t("rounds.noLongerShared");
  }
}
