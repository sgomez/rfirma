//! Lo que se espera en la columna de una firma conjunta: por dónde va la firma de la persona, con lo que suele tardar, o quién está firmando.

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { ProgressBar } from "../design-system/ProgressBar";
import type { RoundSigningStep } from "./round";

/** Lo que suele tardar cada paso, en segundos; lo que tarda el PIN no se sabe. */
const USUAL: Record<RoundSigningStep, number | null> = {
  waitingForTurn: 20,
  signing: null,
  sending: 15,
};

const STEPS: readonly RoundSigningStep[] = ["waitingForTurn", "signing", "sending"];

interface RoundSigningProgressProps {
  step: RoundSigningStep;
  cancelling: boolean;
  onCancel: () => void;
}

export function RoundSigningProgress({ step, cancelling, onCancel }: RoundSigningProgressProps) {
  const { t } = useTranslation();
  const text = useStepText(step);
  const elapsed = useElapsedIn(step);
  const usual = USUAL[step];
  const advance = usual === null ? 0 : Math.min(elapsed / usual, 0.95);
  return (
    <div className="round-waiting">
      <div className="round-waiting__line">
        <span className="rf-body" role="status">
          {text}
        </span>
        <span className="rf-caption rf-text-muted">
          {usual !== null && elapsed > usual ? t("rounds.slow") : <UsualTime step={step} />}
        </span>
      </div>
      <ProgressBar value={STEPS.indexOf(step) + advance} max={STEPS.length} aria-label={text} />
      {step === "waitingForTurn" && (
        <div className="round-actions">
          <Button variant="secondary" disabled={cancelling} onClick={onCancel}>
            {cancelling ? t("rounds.cancelling") : t("actions.cancel")}
          </Button>
        </div>
      )}
    </div>
  );
}

export function SomeoneIsSigning({ name }: { name: string }) {
  const { t } = useTranslation();
  return (
    <div className="round-waiting" role="status">
      <span className="rf-body">{t("rounds.someoneIsSigning", { name })}</span>
      <span className="rf-caption rf-text-muted">{t("rounds.weWillTellYou")}</span>
    </div>
  );
}

function useStepText(step: RoundSigningStep): string {
  const { t } = useTranslation();
  switch (step) {
    case "waitingForTurn":
      return t("rounds.waitingForTurn");
    case "signing":
      return t("rounds.signing");
    case "sending":
      return t("rounds.sending");
  }
}

function UsualTime({ step }: { step: RoundSigningStep }) {
  const { t } = useTranslation();
  switch (step) {
    case "waitingForTurn":
      return t("rounds.usualTurn");
    case "signing":
      return null;
    case "sending":
      return t("rounds.usualSending");
  }
}

/** Los segundos que lleva este paso. */
function useElapsedIn(step: RoundSigningStep): number {
  const [since, setSince] = useState({ step, seconds: 0 });
  useEffect(() => {
    const start = Date.now();
    const timer = setInterval(() => setSince({ step, seconds: (Date.now() - start) / 1000 }), 1000);
    return () => clearInterval(timer);
  }, [step]);
  return since.step === step ? since.seconds : 0;
}
