//! Qué se estampa en el recuadro: las tarjetas de modelo, la frase de *Personalizada* y la rúbrica.

import { useId, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { Switch } from "../design-system/Switch";
import { ErrorNotice } from "../errors/ErrorNotice";
import { FieldError } from "../placement/FieldError";
import type { Certificate } from "./certificate";
import { PhraseEditor } from "./PhraseEditor";
import type { Rubric, RubricFailure } from "./rubric";
import {
  type EmptyBox,
  type PhrasePart,
  rubricRuleFor,
  type VisibleSignature,
} from "./visibleSignature";

interface ModelFieldsetProps {
  signature: VisibleSignature;
  onChangeSignature: (signature: VisibleSignature) => void;
  certificate: Certificate | null;
  rubric: Rubric | null;
  rubricFailure: RubricFailure | null;
  emptyBox: EmptyBox | null;
  onChooseRubric: () => void;
  onOpenHelp?: () => void;
}

/** Qué se estampa en el recuadro: el modelo y la rúbrica (docs/design/panel-de-firma.md § El modelo). */
export function ModelFieldset({
  signature,
  onChangeSignature,
  certificate,
  rubric,
  rubricFailure,
  emptyBox,
  onChooseRubric,
  onOpenHelp,
}: ModelFieldsetProps) {
  const { t, i18n } = useTranslation();
  const modelName = useId();
  const modelTitle = useId();
  const rubricLabelId = useId();
  const rule = rubricRuleFor(signature.content, signature.withRubric);
  const rubricLocked = rule.locked === "on";
  const noImageTitle = t("panel.visibleSignature.rubric.noImageTitle");

  const lastPhrase = useRef<PhrasePart[] | null>(null);
  if (signature.content.model === "custom") lastPhrase.current = signature.content.phrase;

  const selectComplete = () => onChangeSignature({ ...signature, content: { model: "complete" } });
  const selectRubricOnly = () =>
    onChangeSignature({ ...signature, content: { model: "rubricOnly" }, withRubric: true });
  const customPhrase: PhrasePart[] = lastPhrase.current ?? [
    { text: t("panel.visibleSignature.phrase.seedLead") },
    { datum: "signer" },
    { text: t("panel.visibleSignature.phrase.seedJoin") },
    { datum: "signedAt" },
  ];
  const selectCustom = () =>
    onChangeSignature({ ...signature, content: { model: "custom", phrase: customPhrase } });
  const changePhrase = (phrase: PhrasePart[]) =>
    onChangeSignature({ ...signature, content: { model: "custom", phrase } });
  const toggleRubric = () => onChangeSignature({ ...signature, withRubric: !signature.withRubric });

  const signedAtSample = new Intl.DateTimeFormat(i18n.language, { dateStyle: "short" }).format(
    new Date(),
  );
  const samples = useMemo(
    () => ({
      signer: certificate?.stampedSigner ?? t("panel.signed.field.signer"),
      issuer: certificate?.issuer ?? t("panel.signed.field.issuer"),
      signedAt: signedAtSample,
    }),
    [certificate, signedAtSample, t],
  );
  const rubricBeside =
    signature.withRubric &&
    (rubric ? (
      <span className="panel__model-rubric">
        <Icon name="rubric" />
      </span>
    ) : (
      <span className="panel__model-rubric--empty" title={noImageTitle} />
    ));

  return (
    <>
      <fieldset className="panel__model" aria-labelledby={modelTitle}>
        <span className="rf-label panel__model-title" id={modelTitle}>
          {t("panel.visibleSignature.model.title")}
        </span>
        <div className="panel__model-grid">
          <label className="panel__model-card">
            <input
              type="radio"
              className="panel__model-radio"
              name={modelName}
              checked={signature.content.model === "complete"}
              onChange={selectComplete}
            />
            <span className="panel__model-thumbnail" aria-hidden="true">
              {rubricBeside}
              <span className="panel__model-lines">
                <span>{samples.signer}</span>
                <span>{signedAtSample}</span>
                <span>{samples.issuer}</span>
              </span>
            </span>
            <span className="panel__model-name">{t("panel.visibleSignature.model.complete")}</span>
          </label>

          <label
            className={
              rule.rubricOnlySelectable
                ? "panel__model-card"
                : "panel__model-card panel__model-card--disabled"
            }
            title={
              rule.rubricOnlySelectable
                ? undefined
                : t("panel.visibleSignature.model.rubricOnlyDisabled")
            }
          >
            <input
              type="radio"
              className="panel__model-radio"
              name={modelName}
              checked={signature.content.model === "rubricOnly"}
              disabled={!rule.rubricOnlySelectable}
              onChange={selectRubricOnly}
            />
            <span className="panel__model-thumbnail" aria-hidden="true">
              {rule.rubricOnlySelectable && rubric ? (
                <span className="panel__model-rubric panel__model-rubric--full">
                  <Icon name="rubric" />
                </span>
              ) : (
                <span
                  className="panel__model-rubric--empty panel__model-rubric--full"
                  title={rule.rubricOnlySelectable ? noImageTitle : undefined}
                />
              )}
            </span>
            <span className="panel__model-name">
              {t("panel.visibleSignature.model.rubricOnly")}
            </span>
          </label>

          <label className="panel__model-card">
            <input
              type="radio"
              className="panel__model-radio"
              name={modelName}
              checked={signature.content.model === "custom"}
              onChange={selectCustom}
            />
            <span className="panel__model-thumbnail" aria-hidden="true">
              {rubricBeside}
              <span className="panel__model-sketch">
                <span className="panel__model-sketch-row">
                  <span className="panel__model-sketch-text" />
                  <span className="panel__model-sketch-datum" />
                </span>
                <span className="panel__model-sketch-row">
                  <span className="panel__model-sketch-datum" />
                  <span className="panel__model-sketch-text panel__model-sketch-text--short" />
                </span>
              </span>
            </span>
            <span className="panel__model-name">{t("panel.visibleSignature.model.custom")}</span>
          </label>
        </div>
      </fieldset>

      <div className="panel__rubric">
        <div className="panel__rubric-row">
          <Switch
            labelledBy={rubricLabelId}
            checked={rubricLocked || signature.withRubric}
            disabled={rubricLocked}
            title={rubricLocked ? t("panel.visibleSignature.rubric.lockedTitle") : undefined}
            onChange={toggleRubric}
          />
          <span
            id={rubricLabelId}
            className={
              rubricLocked
                ? "panel__rubric-label panel__rubric-label--locked"
                : "panel__rubric-label"
            }
          >
            {t("panel.visibleSignature.rubric.toggle")}
          </span>
          {rubric ? (
            <img
              className="panel__rubric-thumbnail"
              src={rubric.dataUrl}
              width={rubric.width}
              height={rubric.height}
              alt={t("panel.visibleSignature.rubric.thumbnail")}
            />
          ) : (
            <span
              className="panel__rubric-thumbnail panel__rubric-thumbnail--empty"
              title={noImageTitle}
            />
          )}
          <Button variant="secondary" className="panel__rubric-choose" onClick={onChooseRubric}>
            {rubric
              ? t("panel.visibleSignature.rubric.change")
              : t("panel.visibleSignature.rubric.choose")}
          </Button>
        </div>
        {rubricFailure && (
          <ErrorNotice
            situation={rubricFailure.situation}
            technicalDetail={rubricFailure.detail}
            onOpenHelp={onOpenHelp}
          />
        )}
        {emptyBox === "missingRubric" && !rubricFailure && (
          <FieldError>{t("panel.visibleSignature.rubric.missing")}</FieldError>
        )}
      </div>

      {signature.content.model === "custom" && (
        <PhraseEditor
          phrase={signature.content.phrase}
          samples={samples}
          missing={emptyBox === "missingPhrase"}
          onChange={changePhrase}
        />
      )}
    </>
  );
}
