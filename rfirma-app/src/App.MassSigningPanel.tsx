//! La columna derecha de la Firma masiva en la ventana principal: el panel de firma del lote y, al terminar, su resultado.

import type { ComponentProps } from "react";
import { useTranslation } from "react-i18next";
import type { SigningJourney } from "./journey/useSigningJourney";
import { MassSigningResult } from "./signing/MassSigningResult";
import { batchDestinationOf, type MassSigningList } from "./signing/massSigning";
import { NO_PREVIOUS_SIGNATURES } from "./signing/previousSignatures";
import { SigningPanel } from "./signing/SigningPanel";
import type { MassSigning } from "./signing/useMassSigning";

type SignedPages = Parameters<MassSigning["retry"]>[0];

interface MassSigningPanelProps
  extends Pick<
    ComponentProps<typeof SigningPanel>,
    "placementState" | "rubric" | "onOpenHelp" | "onEmptyStore"
  > {
  list: MassSigningList;
  massSigning: MassSigning;
  markedCount: number;
  signedPages: SignedPages;
  journey: SigningJourney;
}

export function MassSigningPanel({
  list,
  massSigning,
  markedCount,
  signedPages,
  journey,
  ...panel
}: MassSigningPanelProps) {
  const { t } = useTranslation();
  const { run } = massSigning;
  if (run.kind === "finished")
    return (
      <MassSigningResult
        report={run.report}
        onOpenFolder={massSigning.openDestination}
        onSignOthers={massSigning.startAgain}
        onRetry={() => massSigning.retry(signedPages)}
      />
    );
  const sign = async () => {
    const order = await journey.batchOrder();
    if (order !== null) await massSigning.sign(order);
  };
  return (
    <SigningPanel
      {...panel}
      document={{
        id: "mass-signing",
        name: t("massSigning.tab", { count: markedCount }),
        sizeBytes: null,
      }}
      previousSignatures={NO_PREVIOUS_SIGNATURES}
      certificate={journey.certificate}
      signature={journey.signature}
      destination={{
        value: batchDestinationOf(list, {
          besideEach: t("massSigning.besideEach"),
          signedName: t("massSigning.signedName"),
          signedNameInFolder: t("massSigning.signedNameInFolder"),
        }),
        chooseSingle: () => massSigning.chooseDestination(signedPages),
      }}
      signing={{
        running: run.kind === "signing",
        label: t("massSigning.signCount", { count: markedCount }),
        disabled: markedCount === 0,
        sign,
        back: massSigning.dismissFailure,
      }}
      failure={run.kind === "idle" ? run.failure : null}
    />
  );
}
