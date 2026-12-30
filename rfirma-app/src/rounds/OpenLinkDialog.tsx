//! El diálogo «Abrir enlace», donde se pega el mensaje recibido: sin botón de aceptar, y con cada problema dicho ahí mismo.

import { useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Icon } from "../design-system/icons";
import type { NamedFailure } from "../errors/classify";
import { errorText } from "../errors/errorMessage";
import { RoundTrouble } from "./RoundTrouble";
import type { PastedLink } from "./usePastedLink";
import "./RoundColumn.css";

interface OpenLinkDialogProps {
  link: PastedLink;
  onClose: () => void;
}

export function OpenLinkDialog({
  link: { text, stage, write, retry },
  onClose,
}: OpenLinkDialogProps) {
  const { t } = useTranslation();
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const opening = stage.kind === "opening";
  useEffect(() => {
    if (!opening) field.current?.focus();
  }, [opening]);
  return (
    <Dialog label={t("rounds.openLink")} className="round-dialog" onClose={onClose}>
      <label className="rf-title" htmlFor={id}>
        {t("rounds.pasteMessage")}
      </label>
      {opening ? (
        <div className="rf-input round-paste round-paste--opening" role="status">
          <Icon name="loading" />
          {t("rounds.opening")}
        </div>
      ) : (
        <textarea
          id={id}
          ref={field}
          className="rf-input round-paste"
          value={text}
          onFocus={(event) => event.currentTarget.select()}
          onChange={(event) => write(event.target.value)}
        />
      )}
      {stage.kind === "failed" && <Trouble failure={stage.failure} />}
      <div className="round-actions">
        <Button variant="ghost" onClick={onClose}>
          {t("actions.cancel")}
        </Button>
        {stage.kind === "failed" && canBeRetried(stage.failure) && (
          <Button variant="primary" onClick={retry}>
            {t("actions.retry")}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

function Trouble({ failure }: { failure: NamedFailure }) {
  const { t } = useTranslation();
  const { title, body } = errorText(failure.situation, t);
  return <RoundTrouble>{body === undefined ? `${title}.` : `${title}. ${body}`}</RoundTrouble>;
}

function canBeRetried({ situation }: NamedFailure): boolean {
  return !["roundLinkMissing", "roundLinkCut", "roundLinkGone", "roundNeedsNewerApp"].includes(
    situation,
  );
}
