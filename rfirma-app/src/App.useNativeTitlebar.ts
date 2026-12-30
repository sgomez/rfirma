//! El estado que se manda a la barra de título nativa y a dónde lleva cada acción que vuelve.

import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { RecentDocument } from "./documents/recents";
import type {
  NativeTitlebar,
  TitlebarAction,
  TitlebarActionName,
  TitlebarRecent,
} from "./shell/nativeTitlebar";

export type TitlebarHandlers = Record<TitlebarActionName, () => void> & {
  recent: (id: string) => void;
  openLink?: () => void;
  openRound?: (id: string) => void;
  removeRound?: (id: string) => void;
};

function dispatch(handlers: TitlebarHandlers, received: TitlebarAction) {
  switch (received.action) {
    case "recent":
      return handlers.recent(received.path);
    case "openRound":
    case "removeRound":
      return handlers[received.action]?.(received.id);
    default:
      return handlers[received.action]?.();
  }
}

function recentEntry(row: RecentDocument): TitlebarRecent {
  return {
    path: row.id,
    name: row.name,
    location: row.location,
    signed: row.badge === "Signed",
    found: row.available,
  };
}

export function useNativeTitlebar(
  titlebar: NativeTitlebar,
  openVisible: boolean,
  warningVisible: boolean,
  recents: readonly RecentDocument[],
  handlers: TitlebarHandlers,
) {
  const { t } = useTranslation();

  useEffect(() => {
    titlebar.show({
      openVisible,
      warningVisible,
      labels: {
        open: t("tabs.open"),
        openTooltip: t("tabs.openPdfShortcut"),
        warning: t("header.attention"),
        menu: t("header.menu"),
        status: t("status.title"),
        preferences: t("header.preferences"),
        feedback: t("header.help"),
        about: t("header.about"),
        recents: t("recents.heading"),
        clearRecents: t("recents.clear"),
        notFound: t("recents.missing"),
        openMenu: t("tabs.openMenu"),
        massSigning: t("massSigning.heading"),
        massSigningFolder: t("tabs.openFolder"),
      },
      recents: recents.map(recentEntry),
      openEntries: {
        pdf: t("tabs.pdf"),
        folder: t("tabs.folder"),
        link: t("tabs.link"),
        roundsHeading: t("rounds.heading"),
        removeRound: t("rounds.removeFromList"),
        roundNews: t("rounds.news"),
        rounds: [],
      },
    });
  }, [titlebar, openVisible, warningVisible, recents, t]);

  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(
    () => titlebar.onAction((received: TitlebarAction) => dispatch(latest.current, received)),
    [titlebar],
  );
}
