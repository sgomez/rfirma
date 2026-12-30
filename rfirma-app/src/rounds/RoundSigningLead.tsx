//! Lo que hay que saber antes de pulsar «Firmar» otra vez en un documento compartido, sobre el panel de firma.

import { useTranslation } from "react-i18next";
import { Admonition } from "../design-system/Admonition";
import type { RoundNotice } from "./roundInHand";

export function RoundSigningLead({ notice }: { notice: RoundNotice | null }) {
  const { t } = useTranslation();
  switch (notice?.kind) {
    case "canSign":
      return <Admonition tone="info" title={t("rounds.youCanSign")} />;
    case "notCounted":
      return (
        <Admonition tone="warning" title={t("rounds.signAgain")}>
          {notice.overtakenBy !== null
            ? t("rounds.overtaken", { name: notice.overtakenBy })
            : notice.why === "late"
              ? t("rounds.tooLate")
              : t("rounds.notArrived")}
        </Admonition>
      );
    case "offline":
      return (
        <Admonition tone="error" title={t("errors.messages.driveUnreachable.title")}>
          {t("rounds.notSigned")}
        </Admonition>
      );
    default:
      return null;
  }
}
