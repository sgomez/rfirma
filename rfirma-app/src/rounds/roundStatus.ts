//! Cómo va una firma conjunta de la lista, dicho para quien la mira. Sin React.

import type { TFunction } from "i18next";
import type { RememberedRound } from "./round";

export function roundStatus({ status, missing }: RememberedRound, t: TFunction): string {
  switch (status) {
    case "awaitsYou":
      return t("rounds.awaitsYou");
    case "awaitsOthers":
      return t("rounds.awaitsOthers", { count: missing });
    case "signedByAll":
      return t("rounds.signedByAll");
    case "expired":
      return t("rounds.expired");
    case "noLongerShared":
      return t("rounds.noLongerShared");
  }
}
