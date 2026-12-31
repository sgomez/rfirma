//! El pie de la columna de los nombres, según por dónde va la creación del enlace.

import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { ProgressBar } from "../design-system/ProgressBar";
import type { NamedFailure } from "../errors/classify";
import { ErrorNotice } from "../errors/ErrorNotice";
import { errorText } from "../errors/errorMessage";
import { inMegabytes } from "./megabytes";
import { RoundTrouble } from "./RoundTrouble";
import type { RoundProgress } from "./round";
import type { GoogleWay, RoundStage } from "./useStartingRound";

interface RoundDraftFootProps {
  stage: Exclude<RoundStage, { kind: "created" }>;
  /** Si hay nombres con los que crear el enlace. */
  ready: boolean;
  onCreate: (way: GoogleWay) => void;
  /** Vuelve a los nombres. */
  onBack: () => void;
  /** Deja de iniciarla. */
  onCancel: () => void;
  onOpenPreferences: () => void;
  onOpenHelp?: () => void;
  /** Lo que puede ocupar el PDF, en bytes. */
  largest: number;
}

export function RoundDraftFoot({
  stage,
  ready,
  onCreate,
  onBack,
  onCancel,
  onOpenPreferences,
  onOpenHelp,
  largest,
}: RoundDraftFootProps) {
  const { t } = useTranslation();
  switch (stage.kind) {
    case "writing":
      return (
        <>
          <span className="rf-caption rf-text-muted">{t("rounds.notice")}</span>
          <Actions onCancel={onCancel}>
            <Button variant="primary" disabled={!ready} onClick={() => onCreate("session")}>
              {t("rounds.createLink")}
            </Button>
          </Actions>
        </>
      );
    case "google":
      return (
        <>
          <span className="rf-body" role="status">
            {t("rounds.signInToGoogle")}
          </span>
          <Actions onCancel={onBack}>
            <Button variant="secondary" onClick={() => onCreate("signIn")}>
              {t("rounds.openAgain")}
            </Button>
          </Actions>
        </>
      );
    case "creating":
      return <Creating progress={stage.progress} />;
    case "failed":
      return (
        <>
          <Failure failure={stage.failure} largest={largest} onOpenHelp={onOpenHelp} />
          <Actions onCancel={onBack}>
            <WayOut
              failure={stage.failure}
              onCreate={onCreate}
              onOpenPreferences={onOpenPreferences}
            />
          </Actions>
        </>
      );
  }
}

function Actions({ onCancel, children }: { onCancel: () => void; children: ReactNode }) {
  const { t } = useTranslation();
  return (
    <div className="round-actions">
      <Button variant="ghost" onClick={onCancel}>
        {t("actions.cancel")}
      </Button>
      {children}
    </div>
  );
}

function Creating({ progress }: { progress: RoundProgress | null }) {
  const { t } = useTranslation();
  return (
    <>
      <span className="rf-body" role="status">
        {t("rounds.creating")}
      </span>
      <ProgressBar
        value={progress?.done ?? 0}
        max={progress?.total ?? 1}
        aria-label={t("rounds.creating")}
      />
    </>
  );
}

function Failure({
  failure,
  largest,
  onOpenHelp,
}: {
  failure: NamedFailure;
  largest: number;
  onOpenHelp?: () => void;
}) {
  const { t, i18n } = useTranslation();
  const { title, body } = errorText(failure.situation, t);
  switch (failure.situation) {
    case "driveUnreachable":
      return <RoundTrouble>{`${title}. ${t("rounds.notCreated")}`}</RoundTrouble>;
    case "driveLinkSharingForbidden":
      return <RoundTrouble>{`${title}.`}</RoundTrouble>;
    case "googleClientMissing":
      return <RoundTrouble>{`${title}. ${body}`}</RoundTrouble>;
    default:
      return (
        <ErrorNotice
          situation={failure.situation}
          technicalDetail={failure.detail}
          figures={{ largest: inMegabytes(largest, i18n.language) }}
          onOpenHelp={onOpenHelp}
        />
      );
  }
}

function WayOut({
  failure,
  onCreate,
  onOpenPreferences,
}: Pick<RoundDraftFootProps, "onCreate" | "onOpenPreferences"> & { failure: NamedFailure }) {
  const { t } = useTranslation();
  switch (failure.situation) {
    case "googleClientMissing":
      return (
        <Button variant="primary" onClick={onOpenPreferences}>
          {t("rounds.ownClient")}
        </Button>
      );
    case "driveLinkSharingForbidden":
      return (
        <Button variant="primary" onClick={() => onCreate("otherAccount")}>
          {t("rounds.otherAccount")}
        </Button>
      );
    case "roundDocumentTooLarge":
      return null;
    default:
      return (
        <Button variant="primary" onClick={() => onCreate("session")}>
          {t("actions.retry")}
        </Button>
      );
  }
}
