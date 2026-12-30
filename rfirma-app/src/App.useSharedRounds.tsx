//! Los documentos compartidos en la ventana principal: el diálogo donde se pega su enlace y, de la pestaña que hay delante, su columna y su panel.

import { type ReactNode, useEffect, useState } from "react";
import type { DocumentInHand } from "./documents/document";
import type { Documents } from "./documents/useDocuments";
import { OpenLinkDialog } from "./rounds/OpenLinkDialog";
import type { RoundLife } from "./rounds/RoundColumn";
import type { RememberedRound, RoundsBackend, SharedRound } from "./rounds/round";
import { SharedRoundColumn } from "./rounds/SharedRoundColumn";
import { SharedRoundPanel } from "./rounds/SharedRoundPanel";
import { usePastedLink } from "./rounds/usePastedLink";

interface OpenedRound {
  round: SharedRound;
  life: RoundLife;
}

interface SharedRounds {
  openLink: () => void;
  /** «Abrir enlace», si está delante. */
  dialog: ReactNode;
  /** Lo que rodea al documento compartido que hay delante, o `null` si no lo es. */
  inFront: { column: ReactNode; panel: ReactNode } | null;
}

export function useSharedRounds(
  rounds: RoundsBackend,
  { accept, reopen }: Pick<Documents, "accept" | "reopen">,
  active: DocumentInHand | null,
): SharedRounds {
  const [opened, setOpened] = useState<Readonly<Record<string, OpenedRound>>>({});
  const [asking, setAsking] = useState(false);

  useEffect(
    () => rounds.onChanged((remembered) => setOpened((was) => closedAsIn(remembered, was))),
    [rounds],
  );

  const show = async (round: SharedRound) => {
    setAsking(false);
    const life = round.expired ? "expired" : "open";
    setOpened((was) => ({ ...was, [round.id]: { round, life } }));
    await accept(inHandOf(round));
    // La pestaña puede estar ya delante, con una versión anterior del documento.
    reopen();
  };

  const shown = active?.shared ? opened[active.id] : undefined;
  return {
    openLink: () => setAsking(true),
    dialog: asking ? (
      <PastingLink
        open={rounds.open}
        onOpened={(round) => void show(round)}
        onClose={() => setAsking(false)}
      />
    ) : null,
    inFront: shown
      ? { column: <SharedRoundColumn {...shown} />, panel: <SharedRoundPanel {...shown} /> }
      : null,
  };
}

function PastingLink({
  open,
  onOpened,
  onClose,
}: {
  open: RoundsBackend["open"];
  onOpened: (round: SharedRound) => void;
  onClose: () => void;
}) {
  return <OpenLinkDialog link={usePastedLink(open, onOpened)} onClose={onClose} />;
}

function inHandOf({ id, documentName }: SharedRound): DocumentInHand {
  return {
    id,
    name: documentName,
    badge: "Unsigned",
    modified: null,
    placement: null,
    remembered: false,
    shared: true,
  };
}

/** Las abiertas, con las que mientras tanto han caducado o se han dejado de compartir. */
function closedAsIn(
  remembered: readonly RememberedRound[],
  opened: Readonly<Record<string, OpenedRound>>,
): Readonly<Record<string, OpenedRound>> {
  const next = { ...opened };
  for (const { id, status } of remembered) {
    const known = next[id];
    if (known && (status === "expired" || status === "noLongerShared"))
      next[id] = { ...known, life: status };
  }
  return next;
}
