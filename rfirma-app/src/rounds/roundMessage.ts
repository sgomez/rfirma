//! El mensaje de una firma conjunta, el mismo para todas las personas, con el enlace en su propia línea. Sin React.

import type { TFunction } from "i18next";
import { lastDay } from "./dates";
import type { CreatedRound } from "./round";

const HOME_PAGE = "https://rfirma.com";

export interface RoundMessage {
  subject: string;
  body: string;
}

export function roundMessage(
  t: TFunction,
  name: string,
  { link, expiresAt }: CreatedRound,
  locale: string,
): RoundMessage {
  return {
    subject: t("rounds.message.subject", { name }),
    body: [
      t("rounds.message.what", { name, date: lastDay(expiresAt, locale) }),
      t("rounds.message.how"),
      link,
      t("rounds.message.install", { url: HOME_PAGE }),
      t("rounds.message.doNotForward"),
    ].join("\n\n"),
  };
}
