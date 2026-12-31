//! «Iniciar firma conjunta…», el botón que cierra el panel derecho cuando el documento lo admite, desactivado y con el porqué si el PDF no cabe.

import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { inMegabytes } from "./megabytes";
import "./StartRoundButton.css";

export function StartRoundButton({
  bytes,
  largest,
  disabled,
  onClick,
}: {
  /** Lo que ocupa el PDF y lo que puede ocupar. */
  bytes: number;
  largest: number;
  disabled: boolean;
  onClick: () => void;
}) {
  const { t, i18n } = useTranslation();
  const reason = useId();
  const tooLarge = bytes > largest;
  return (
    <div className="start-round">
      <Button
        variant="secondary"
        disabled={disabled || tooLarge}
        aria-describedby={tooLarge ? reason : undefined}
        onClick={onClick}
      >
        {t("rounds.start")}
      </Button>
      {tooLarge && (
        <span id={reason} className="rf-caption rf-text-muted">
          {t("rounds.tooLarge", {
            size: inMegabytes(bytes, i18n.language),
            largest: inMegabytes(largest, i18n.language),
          })}
        </span>
      )}
    </div>
  );
}
