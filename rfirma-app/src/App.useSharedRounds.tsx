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

export interface SharedRounds {
  /** Trae delante un documento compartido recién abierto. */
  show: (round: SharedRound) => Promise<void>;
  /** Pone al día uno que ya está abierto, sin traerlo delante. */
  update: (round: SharedRound) => void;
  /** Han dejado de compartir uno que está abierto. */
  isGone: (id: string) => void;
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
  const [opened, setOpened] = useState<OpenedRounds>({});
  const [asking, setAsking] = useState(false);

  useEffect(
    () =>
      rounds.onChanged((remembered) =>
        setOpened((was) =>
          remembered.reduce((now, { id, status }) => closed(now, id, status), was),
        ),
      ),
    [rounds],
  );

  const note = (round: SharedRound) => {
    const life = round.expired ? "expired" : "open";
    setOpened((was) => ({ ...was, [round.id]: { round, life } }));
  };

  const show = async (round: SharedRound) => {
    setAsking(false);
    note(round);
    await accept(inHandOf(round));
    // La pestaña puede estar ya delante, con una versión anterior del documento.
    reopen();
  };

  const update = (round: SharedRound) => {
    const before = opened[round.id]?.round;
    note(round);
    if (active?.id === round.id && before && signaturesIn(before) !== signaturesIn(round)) reopen();
  };

  const shown = active?.shared ? opened[active.id] : undefined;
  return {
    show,
    update,
    isGone: (id) => setOpened((was) => closed(was, id, "noLongerShared")),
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

type OpenedRounds = Readonly<Record<string, OpenedRound>>;

/** Las abiertas, con esa cerrada si ha caducado o se ha dejado de compartir. */
function closed(opened: OpenedRounds, id: string, status: RememberedRound["status"]): OpenedRounds {
  const known = opened[id];
  if (!known || (status !== "expired" && status !== "noLongerShared")) return opened;
  return { ...opened, [id]: { ...known, life: status } };
}

function signaturesIn({ signers }: SharedRound): number {
  return signers.filter(({ state }) => state === "signed").length;
}
