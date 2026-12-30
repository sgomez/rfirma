//! Iniciar una firma conjunta desde la ventana principal: el botón del panel derecho y, una vez iniciada, su columna, su panel y su diálogo.

import type { ReactNode } from "react";
import { type DocumentInHand, isAPdf } from "./documents/document";
import type { Documents } from "./documents/useDocuments";
import type { SigningJourney } from "./journey/useSigningJourney";
import { isToday } from "./rounds/dates";
import type { GoogleAccount } from "./rounds/googleAccount";
import { RoundCreatedDialog } from "./rounds/RoundCreatedDialog";
import type { RoundsBackend } from "./rounds/round";
import { StartingRoundColumn } from "./rounds/StartingRoundColumn";
import { StartRoundButton } from "./rounds/StartRoundButton";
import type { Clock } from "./rounds/useFreshness";
import { type SignedDocumentInFront, useRoundOffer } from "./rounds/useRoundOffer";
import { useStartingRound } from "./rounds/useStartingRound";
import { SignedDocumentPanel } from "./signing/SignaturesPanel";

interface StartRoundInput {
  rounds: RoundsBackend;
  google: GoogleAccount;
  documents: Pick<Documents, "active" | "tabs">;
  /** Con la Firma masiva delante no se enseña ninguna. */
  hidden: boolean;
  journey: SigningJourney;
  certificates: unknown;
  onOpenPreferences: () => void;
  onOpenHelp: () => void;
  clock: Clock;
  now: Date;
  onCreated: Parameters<typeof useStartingRound>[0]["onCreated"];
  onOpenedLater: Parameters<typeof useStartingRound>[0]["onOpenedLater"];
}

interface StartRound {
  button: ReactNode;
  /** Lo iniciado con el documento que hay delante, o `null`. */
  started: { column: ReactNode; panel: ReactNode; dialog: ReactNode; keepsBox: boolean } | null;
  /** Mientras se crea un enlace no se deja su documento. */
  creating: boolean;
}

export function useStartRound({
  rounds,
  google,
  documents: { active, tabs },
  hidden,
  journey,
  certificates,
  onOpenPreferences,
  onOpenHelp,
  clock,
  now,
  onCreated,
  onOpenedLater,
}: StartRoundInput): StartRound {
  const offer = useRoundOffer(rounds, hidden ? null : signedInFront(active, journey), certificates);
  const starting = useStartingRound({
    rounds,
    google,
    activeId: hidden ? null : (active?.id ?? null),
    openIds: tabs.map(({ id }) => id),
    offer,
    clock,
    onCreated,
    onOpenedLater,
  });
  const { shown, creating } = starting;
  const button = offer && (
    <StartRoundButton disabled={journey.signals.signing} onClick={starting.start} />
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
          signedAt={signedAt !== null && isToday(signedAt) ? signedAt : null}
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

/** El documento activo, si se acaba de firmar o ya traía firmas y admite más. */
function signedInFront(
  active: DocumentInHand | null,
  { acknowledgement, previousSignatures }: SigningJourney,
): SignedDocumentInFront | null {
  if (acknowledgement !== null) {
    const { documentName: name, signedAt, signatures, findings } = acknowledgement;
    return { document: null, name, signedAt, signatures, findings };
  }
  if (active === null || !isAPdf(active)) return null;
  const { signatures, findings, closed } = previousSignatures;
  if (signatures.length === 0 || closed === true) return null;
  return { document: active.id, name: active.name, signedAt: null, signatures, findings };
}
