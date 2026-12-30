//! La franja de la columna de una firma conjunta que dice de cuándo es lo que se ve, con «Actualizar».

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { formatSignedTime } from "../signing/signedAt";
import { isSameDay, shortDay } from "./dates";
import type { Asked, Freshness } from "./freshness";

export interface RoundFreshnessProps {
  freshness: Freshness;
  /** Para saber si la hora es de hoy. */
  now: Date;
  onUpdate: () => void;
}

export function RoundFreshness({ freshness: { at, asked }, now, onUpdate }: RoundFreshnessProps) {
  const { t } = useTranslation();
  const role = roleOf(asked);
  return (
    <div className="round-freshness">
      <span key={role ?? "silent"} className="rf-caption rf-text-muted" role={role}>
        {asked === "updating" ? (
          t("rounds.updating")
        ) : (
          <>
            <Trouble asked={asked} />
            <UpdatedAt at={at} now={now} />
          </>
        )}
      </span>
      {asked !== "updating" && (
        <Button variant="ghost" className="round-freshness__update" onClick={onUpdate}>
          {t("rounds.update")}
        </Button>
      )}
    </div>
  );
}

/** Solo se anuncia lo que ha pedido la persona. */
function roleOf(asked: Asked): "status" | "alert" | undefined {
  switch (asked) {
    case "updating":
    case "updated":
      return "status";
    case "offline":
    case "failed":
      return "alert";
    case null:
      return undefined;
  }
}

function Trouble({ asked }: { asked: Asked }) {
  const { t } = useTranslation();
  if (asked !== "offline" && asked !== "failed") return null;
  return (
    <>
      <span className="round-trouble">
        {asked === "offline" ? t("rounds.offline") : t("rounds.notUpdated")}
      </span>{" "}
    </>
  );
}

function UpdatedAt({ at, now }: { at: Date; now: Date }) {
  const { t, i18n } = useTranslation();
  const time = formatSignedTime(at, i18n.language);
  if (isSameDay(at, now)) return t("rounds.updatedAt", { time });
  return t("rounds.updatedOn", { date: shortDay(at, i18n.language), time });
}
