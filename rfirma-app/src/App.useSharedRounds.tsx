//! Los documentos compartidos en la ventana principal: el diálogo donde se pega su enlace, cuál hay delante y, tras `useSharedRoundView`, su columna y su panel con el de firma dentro.

import { type ComponentProps, type ReactNode, useEffect, useRef, useState } from "react";
import type { RoundSharing } from "./App.useRoundSharing";
import type { DocumentInHand } from "./documents/document";
import type { Documents } from "./documents/useDocuments";
import type { SigningJourney } from "./journey/useSigningJourney";
import { OpenLinkDialog } from "./rounds/OpenLinkDialog";
import { RoundSigningLead } from "./rounds/RoundSigningLead";
import { RoundWho } from "./rounds/RoundWho";
import type { RememberedRound, RoundsBackend, SharedRound } from "./rounds/round";
import {
  asOrganizer,
  isWhoSettled,
  meIn,
  type RoundInHand,
  rivalIn,
  signedAsOrganizer,
} from "./rounds/roundInHand";
import { SharedRoundColumn } from "./rounds/SharedRoundColumn";
import { SharedRoundPanel } from "./rounds/SharedRoundPanel";
import { usePastedLink } from "./rounds/usePastedLink";
import type { RoundList } from "./rounds/useRoundList";
import { type RoundsInHand, useRoundsInHand } from "./rounds/useRoundsInHand";
import { SigningPanel } from "./signing/SigningPanel";

export interface SharedRounds {
  /** Trae delante un documento compartido recién abierto. */
  show: (round: SharedRound) => Promise<void>;
  /** Pone en la pestaña de un documento propio la del que se acaba de compartir. */
  showInstead: (documentId: string, round: SharedRound) => void;
  /** Si el que hay delante lo organiza la persona. */
  yours: boolean;
  /** Pone al día uno que ya está abierto, sin traerlo delante. */
  update: (round: SharedRound) => void;
  /** Han dejado de compartir uno que está abierto. */
  isGone: (id: string) => void;
  /** Se ha quitado de la lista. */
  forget: (id: string) => void;
  openLink: () => void;
  /** «Abrir enlace», si está delante. */
  dialog: ReactNode;
  /** El documento compartido que hay delante, o `null` si no lo es. */
  inFront: RoundInHand | null;
  inHand: RoundsInHand;
}

export function useSharedRounds(
  rounds: RoundsBackend,
  {
    accept,
    replace,
    reopen,
    tabs,
    active,
  }: Pick<Documents, "accept" | "replace" | "reopen" | "tabs" | "active">,
  front: DocumentInHand | null,
  known: readonly RememberedRound[],
): SharedRounds {
  const [asking, setAsking] = useState(false);
  // Sin llavero no se recuerdan, y siguen siendo de la persona.
  const createdHere = useRef(new Set<string>());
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
    reopen(round.id);
  };

  const stored = front?.shared ? (inHand.byId[front.id] ?? null) : null;
  const yours =
    stored !== null &&
    (createdHere.current.has(stored.round.id) ||
      known.some((one) => one.id === stored.round.id && one.yours) ||
      signedAsOrganizer(stored));

  return {
    show,
    showInstead: (documentId, round) => {
      createdHere.current.add(round.id);
      inHand.opened(round);
      replace(documentId, inHandOf(round));
    },
    yours,
    update: inHand.update,
    isGone: inHand.isGone,
    forget: inHand.forget,
    openLink: () => setAsking(true),
    dialog: asking ? (
      <PastingLink
        open={rounds.open}
        onOpened={(round) => void show(round)}
        onClose={() => setAsking(false)}
      />
    ) : null,
    inFront: stored !== null && yours ? asOrganizer(stored) : stored,
    inHand,
  };
}

interface SharedRoundViewInput
  extends Pick<
    ComponentProps<typeof SigningPanel>,
    "placementState" | "rubric" | "onOpenHelp" | "onEmptyStore"
  > {
  sharedRounds: SharedRounds;
  roundList: Pick<RoundList, "freshness" | "now" | "update">;
  sharing: RoundSharing;
  journey: SigningJourney;
  sizeBytes: number | null;
}

/** Lo que rodea al documento compartido que hay delante, o `null` si no lo es. */
export function useSharedRoundView({
  sharedRounds: { inFront, inHand },
  roundList: { freshness, now, update },
  sharing,
  journey,
  sizeBytes,
  ...panel
}: SharedRoundViewInput): { column: ReactNode; panel: ReactNode } | null {
  const { state } = journey.certificate;
  const certificate = state.kind === "chosen" ? state.certificate.id : null;
  const { identify, dismiss } = inHand;
  const id = inFront?.round.id ?? null;
  const idle = inFront?.step === null;
  const round = inFront?.round;
  const chosen = inFront?.chosen;
  // Hasta encontrar los certificados no se sabe si alguno ya ha firmado, y no se pregunta.
  const searching = state.kind === "loading";
  // biome-ignore lint/correctness/useExhaustiveDependencies: la respuesta depende de cómo va y de quién ha dicho que es.
  useEffect(() => {
    if (id !== null && !searching && idle) void identify(id, certificate);
  }, [identify, id, certificate, searching, idle, round, chosen]);

  const isAsked = inFront !== null && !isWhoSettled(inFront);
  const hasFailed = inFront?.notice?.kind === "failed";
  const isRefused = journey.failure !== null;
  const { back } = journey.signing;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `dismiss` y `back` cambian en cada pintada.
  useEffect(() => {
    if (id === null || !isAsked) return;
    if (hasFailed) dismiss(id);
    if (isRefused) back();
  }, [id, isAsked, hasFailed, isRefused]);

  if (inFront === null) return null;
  const { identified, notice } = inFront;
  const documentId = inFront.round.id;
  const isKnown =
    identified !== null &&
    identified.certificate === certificate &&
    identified.chosen === inFront.chosen &&
    identified.round === inFront.round;
  const failure = notice?.kind === "failed" ? notice.failure : journey.failure;
  const known = freshness[documentId];
  return {
    column: (
      <SharedRoundColumn
        inHand={inFront}
        onStopWaiting={() => inHand.stopWaiting(documentId)}
        freshness={
          known === undefined
            ? null
            : {
                freshness: known,
                now,
                onUpdate: () => void update(documentId, inHand.lookAgain),
              }
        }
        owner={sharing.owner}
      />
    ),
    panel: (
      <SharedRoundPanel
        inHand={inFront}
        onCheck={() => void inHand.check(documentId)}
        whenComplete={sharing.whenComplete}
      >
        <SigningPanel
          {...panel}
          document={{ id: documentId, name: inFront.round.documentName, sizeBytes }}
          previousSignatures={journey.previousSignatures}
          certificate={journey.certificate}
          signature={journey.signature}
          destination={null}
          lead={
            <>
              <RoundSigningLead notice={notice} />
              <RoundWho inHand={inFront} onChoose={(signer) => inHand.choose(documentId, signer)} />
            </>
          }
          onlyLead={isAsked}
          failure={isAsked ? null : failure}
          signing={{
            running: inFront.step !== null,
            disabled:
              !isKnown ||
              meIn(inFront) === null ||
              rivalIn(inFront) !== null ||
              inHand.signing !== null,
            sign: journey.signing.sign,
            back: () => {
              back();
              dismiss(documentId);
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
