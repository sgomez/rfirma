//! Los documentos compartidos en la ventana principal: el diálogo donde se pega su enlace, cuál hay delante y, tras `useSharedRoundView`, su columna y su panel con el de firma dentro.

import { type ComponentProps, type ReactNode, useEffect, useState } from "react";
import type { DocumentInHand } from "./documents/document";
import type { Documents } from "./documents/useDocuments";
import type { SigningJourney } from "./journey/useSigningJourney";
import { OpenLinkDialog } from "./rounds/OpenLinkDialog";
import { RoundSigningLead } from "./rounds/RoundSigningLead";
import type { RoundsBackend, SharedRound } from "./rounds/round";
import { meIn, type RoundInHand, rivalIn } from "./rounds/roundInHand";
import { SharedRoundColumn } from "./rounds/SharedRoundColumn";
import { SharedRoundPanel } from "./rounds/SharedRoundPanel";
import { usePastedLink } from "./rounds/usePastedLink";
import { type RoundsInHand, useRoundsInHand } from "./rounds/useRoundsInHand";
import { SigningPanel } from "./signing/SigningPanel";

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
  /** El documento compartido que hay delante, o `null` si no lo es. */
  inFront: RoundInHand | null;
  inHand: RoundsInHand;
}

export function useSharedRounds(
  rounds: RoundsBackend,
  { accept, reopen, tabs, active }: Pick<Documents, "accept" | "reopen" | "tabs" | "active">,
  front: DocumentInHand | null,
): SharedRounds {
  const [asking, setAsking] = useState(false);
  const inHand = useRoundsInHand(
    rounds,
    tabs.filter(({ shared }) => shared).map(({ id }) => id),
    (id) => {
      if (id === active?.id) reopen();
    },
  );

  const show = async (round: SharedRound) => {
    setAsking(false);
    inHand.opened(round);
    await accept(inHandOf(round));
    // La pestaña puede estar ya delante, con una versión anterior del documento.
    reopen();
  };

  return {
    show,
    update: inHand.update,
    isGone: inHand.isGone,
    openLink: () => setAsking(true),
    dialog: asking ? (
      <PastingLink
        open={rounds.open}
        onOpened={(round) => void show(round)}
        onClose={() => setAsking(false)}
      />
    ) : null,
    inFront: front?.shared ? (inHand.byId[front.id] ?? null) : null,
    inHand,
  };
}

interface SharedRoundViewInput
  extends Pick<
    ComponentProps<typeof SigningPanel>,
    "placementState" | "rubric" | "onOpenHelp" | "onEmptyStore"
  > {
  sharedRounds: SharedRounds;
  journey: SigningJourney;
  sizeBytes: number | null;
}

/** Lo que rodea al documento compartido que hay delante, o `null` si no lo es. */
export function useSharedRoundView({
  sharedRounds: { inFront, inHand },
  journey,
  sizeBytes,
  ...panel
}: SharedRoundViewInput): { column: ReactNode; panel: ReactNode } | null {
  const { state } = journey.certificate;
  const certificate = state.kind === "chosen" ? state.certificate.id : null;
  const { identify } = inHand;
  const id = inFront?.round.id ?? null;
  const idle = inFront?.step === null;
  const round = inFront?.round;
  const chosen = inFront?.chosen;
  // biome-ignore lint/correctness/useExhaustiveDependencies: la respuesta depende de cómo va y de quién ha dicho que es.
  useEffect(() => {
    if (id !== null && certificate !== null && idle) void identify(id, certificate);
  }, [identify, id, certificate, idle, round, chosen]);

  if (inFront === null) return null;
  const { identified, notice } = inFront;
  const documentId = inFront.round.id;
  const isKnown =
    identified !== null &&
    identified.certificate === certificate &&
    identified.chosen === inFront.chosen &&
    identified.round === inFront.round;
  return {
    column: (
      <SharedRoundColumn
        inHand={inFront}
        onChoose={(signer) => inHand.choose(documentId, signer)}
        onNotMe={() => inHand.notMe(documentId)}
        onStopWaiting={() => inHand.stopWaiting(documentId)}
      />
    ),
    panel: (
      <SharedRoundPanel inHand={inFront} onCheck={() => void inHand.check(documentId)}>
        <SigningPanel
          {...panel}
          document={{ id: documentId, name: inFront.round.documentName, sizeBytes }}
          previousSignatures={journey.previousSignatures}
          certificate={journey.certificate}
          signature={journey.signature}
          destination={null}
          lead={<RoundSigningLead notice={notice} />}
          failure={notice?.kind === "failed" ? notice.failure : journey.failure}
          signing={{
            running: inFront.step !== null,
            disabled:
              !isKnown ||
              meIn(inFront) === null ||
              rivalIn(inFront) !== null ||
              inHand.signing !== null,
            sign: journey.signing.sign,
            back: () => {
              journey.signing.back();
              inHand.dismiss(documentId);
            },
          }}
        />
      </SharedRoundPanel>
    ),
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
