//! Iniciar una firma conjunta desde la ventana principal: el botón del panel derecho y, una vez iniciada, su columna, su panel y su diálogo.

import { type ReactNode, useRef } from "react";
import type { MainWindowPorts } from "./App.ports";
import type { RoundSharing } from "./App.useRoundSharing";
import { type DocumentInHand, isAPdf } from "./documents/document";
import type { Documents } from "./documents/useDocuments";
import type { SigningJourney } from "./journey/useSigningJourney";
import { isSameDay } from "./rounds/dates";
import { RoundCreatedDialog } from "./rounds/RoundCreatedDialog";
import { StartingRoundColumn } from "./rounds/StartingRoundColumn";
import { StartRoundButton } from "./rounds/StartRoundButton";
import type { RoundList } from "./rounds/useRoundList";
import { type DocumentInFront, useRoundOffer } from "./rounds/useRoundOffer";
import { useStartingRound } from "./rounds/useStartingRound";
import { SignedDocumentPanel } from "./signing/SignaturesPanel";
import type { CertificateListing } from "./signing/useCertificateListing";

interface StartRoundInput {
  roundList: Pick<RoundList, "backend" | "now">;
  sharing: Pick<RoundSharing, "created" | "openedLater">;
  ports: Pick<MainWindowPorts, "googleAccount" | "clock">;
  documents: Pick<Documents, "active" | "tabs">;
  /** Con la Firma en lote delante no se enseña ninguna. */
  hidden: boolean;
  journey: SigningJourney;
  certificates: CertificateListing;
  onOpenPreferences: () => void;
  onOpenHelp: () => void;
}

interface StartRound {
  button: ReactNode;
  /** Lo iniciado con el documento que hay delante, o `null`. */
  started: { column: ReactNode; panel: ReactNode; dialog: ReactNode; keepsBox: boolean } | null;
  /** Mientras se crea un enlace no se deja su documento. */
  creating: boolean;
}

export function useStartRound({
  roundList: { backend: rounds, now },
  sharing,
  ports: { googleAccount: google, clock },
  documents: { active, tabs },
  hidden,
  journey,
  certificates,
  onOpenPreferences,
  onOpenHelp,
}: StartRoundInput): StartRound {
  const searched = useRef(false);
  searched.current ||= certificates.kind !== "loading";
  const offer = useRoundOffer(
    rounds,
    hidden ? null : documentInFront(active, journey, searched.current),
    certificates,
  );
  const starting = useStartingRound({
    rounds,
    google,
    activeId: hidden ? null : (active?.id ?? null),
    openIds: tabs.map(({ id }) => id),
    offer,
    clock,
    onCreated: sharing.created,
    onOpenedLater: sharing.openedLater,
  });
  const { shown, creating } = starting;
  const button = offer && (
    <StartRoundButton
      bytes={offer.bytes}
      largest={offer.largest}
      disabled={journey.signals.signing}
      onClick={starting.start}
    />
  );
  if (shown === null) return { button, started: null, creating };

  const { signedAt, signatures, findings } = shown.source;
  return {
    button,
    creating,
    started: {
      column: (
        <StartingRoundColumn
          round={shown}
          actions={starting}
          now={now}
          onOpenPreferences={onOpenPreferences}
          onOpenHelp={onOpenHelp}
        />
      ),
      panel: (
        <SignedDocumentPanel
          signedAt={signedAt !== null && isSameDay(signedAt, now) ? signedAt : null}
          signatures={signatures}
          findings={findings}
        />
      ),
      dialog:
        shown.announcing && shown.stage.kind === "created" ? (
          <RoundCreatedDialog
            expiresAt={shown.stage.round.expiresAt}
            copied={shown.copied}
            mailNotOpened={shown.mailNotOpened}
            onCopy={() => void starting.copyMessage()}
            onMail={() => void starting.mailMessage()}
            onClose={starting.closeAnnouncement}
          />
        ) : null,
      // El recién firmado conserva el recuadro con el que se firmó.
      keepsBox: journey.acknowledgement !== null,
    },
  };
}

/** El documento activo, si se acaba de firmar o es un PDF que admite firmas. */
function documentInFront(
  active: DocumentInHand | null,
  { acknowledgement, previousSignatures, previousSignaturesRead }: SigningJourney,
  searched: boolean,
): DocumentInFront | null {
  if (acknowledgement !== null) {
    const { documentName: name, signedAt, signatures, findings } = acknowledgement;
    return { document: null, name, signedAt, signatures, findings };
  }
  if (active === null || !isAPdf(active) || !previousSignaturesRead) return null;
  const { signatures, findings, closed } = previousSignatures;
  // Sin la primera búsqueda no se sabe si alguna de las firmas es de la persona.
  if (closed === true || (signatures.length > 0 && !searched)) return null;
  return { document: active.id, name: active.name, signedAt: null, signatures, findings };
}
