//! La columna «¿Quién más firma?»: la persona, ya firmada, un campo por cada una de las demás y el pie de crear el enlace.

import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Badge } from "../design-system/Badge";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { type NameField, namesIn, pastedNames, renamed, spread, without } from "./names";
import { RoundPerson } from "./RoundPerson";
import { RoundTrouble } from "./RoundTrouble";
import { MAX_GUESTS } from "./round";
import "../signing/MassSigningCenter.css";
import "./RoundColumn.css";

interface RoundDraftColumnProps {
  organizer: string;
  signedAt: Date | null;
  fields: readonly NameField[];
  /** Mientras se crea el enlace los nombres no se tocan. */
  locked: boolean;
  onChange: (fields: readonly NameField[]) => void;
  children: ReactNode;
}

export function RoundDraftColumn({
  organizer,
  signedAt,
  fields,
  locked,
  onChange,
  children,
}: RoundDraftColumnProps) {
  const { t } = useTranslation();
  const [startsEmpty] = useState(() => namesIn(fields).length === 0);
  return (
    <section className="mass-signing__list" aria-label={t("rounds.whoElse")}>
      <div className="round-column__head">
        <span className="rf-title">{t("rounds.whoElse")}</span>
        <Badge>{t("rounds.experimental")}</Badge>
      </div>
      <fieldset
        className="mass-signing__rows round-people"
        aria-label={t("rounds.signers")}
        disabled={locked}
      >
        <RoundPerson name={organizer} you state="signed" signedAt={signedAt} />
        {fields.map((field, index) => (
          <div className="round-name" key={field.key}>
            <input
              className="rf-input"
              placeholder={t("rounds.name")}
              aria-label={t("rounds.person", { number: index + 1 })}
              // biome-ignore lint/a11y/noAutofocus: la columna se abre para escribir.
              autoFocus={startsEmpty && index === 0}
              value={field.name}
              onChange={(event) => onChange(renamed(fields, field.key, event.target.value))}
              onPaste={(event) => {
                const names = pastedNames(event.clipboardData.getData("text"));
                if (names.length < 2) return;
                event.preventDefault();
                onChange(spread(fields, field.key, names));
              }}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return;
                event.preventDefault();
                event.currentTarget.parentElement?.nextElementSibling
                  ?.querySelector("input")
                  ?.focus();
              }}
            />
            {field.name !== "" && (
              <Button
                variant="ghost"
                size="sm"
                aria-label={t("rounds.removePerson", { name: field.name })}
                onClick={() => onChange(without(fields, field.key))}
              >
                <Icon name="close" />
              </Button>
            )}
          </div>
        ))}
        {namesIn(fields).length > MAX_GUESTS && (
          <RoundTrouble>{t("rounds.tooMany", { max: MAX_GUESTS + 1 })}</RoundTrouble>
        )}
      </fieldset>
      <div className="round-column__foot">{children}</div>
    </section>
  );
}
