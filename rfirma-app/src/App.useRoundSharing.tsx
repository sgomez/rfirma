//! Seguir y terminar un documento compartido en la ventana principal: mandar otra vez el mensaje, dejar de compartirlo y guardar el PDF firmado por todos.

import { type ReactNode, useState } from "react";
import type { SharedRounds } from "./App.useSharedRounds";
import type { GoogleAccount } from "./rounds/googleAccount";
import { RoundCreatedDialog } from "./rounds/RoundCreatedDialog";
import { RoundOwnerMenu } from "./rounds/RoundOwnerMenu";
import { RoundSaveFoot } from "./rounds/RoundSaveFoot";
import { RoundShareFoot } from "./rounds/RoundShareFoot";
import { RoundStopDialog } from "./rounds/RoundStopDialog";
import type { CreatedRound, RoundsBackend } from "./rounds/round";
import { isComplete, isNobodyElseSigned } from "./rounds/roundInHand";
import { useRoundMessage } from "./rounds/useRoundMessage";
import { useSavedRounds } from "./rounds/useSavedRounds";
import { useStopSharing } from "./rounds/useStopSharing";
import type { SignedDocumentOpener } from "./signing/destination";
import { useSignedDocumentOpening } from "./signing/useSignedDocumentOpening";

interface RoundSharingInput {
  rounds: RoundsBackend;
  google: GoogleAccount;
  opener: SignedDocumentOpener;
  shared: Pick<SharedRounds, "inFront" | "yours" | "showInstead">;
  onStopped: (id: string) => void;
}

export interface RoundSharing {
  /** Lo que solo tiene quien organiza el que hay delante. */
  owner: { action: ReactNode; foot: ReactNode } | undefined;
  /** El pie del panel cuando han firmado todos. */
  whenComplete: ReactNode;
  dialog: ReactNode;
  /** Lleva la pestaña al documento recién compartido y lo anuncia; falla si no se ha podido abrir. */
  created: (documentId: string, created: CreatedRound) => Promise<void>;
  /** Lleva la pestaña a uno compartido que no se pudo abrir al crearlo. */
  openedLater: (documentId: string, created: CreatedRound) => Promise<void>;
}

export function useRoundSharing({
  rounds,
  google,
  opener,
  shared: { inFront, yours, showInstead },
  onStopped,
}: RoundSharingInput): RoundSharing {
  const [announced, setAnnounced] = useState<CreatedRound & { id: string }>();
  const round = inFront?.round ?? null;
  const message = useRoundMessage(rounds, yours ? round : null);
  const saving = useSavedRounds(rounds);
  const stopping = useStopSharing(rounds, google, onStopped);
  const opening = useSignedDocumentOpening(opener);

  const openInstead = async (documentId: string, link: CreatedRound) => {
    const opened = await rounds.open(link.link);
    message.know(opened.id, link);
    showInstead(documentId, opened);
    return opened.id;
  };
  const created = async (documentId: string, link: CreatedRound) => {
    const id = await openInstead(documentId, link);
    setAnnounced({ ...link, id });
  };
  const openedLater = async (documentId: string, link: CreatedRound) => {
    await openInstead(documentId, link);
  };

  const dialog = () => {
    const { asked } = stopping;
    if (asked !== null)
      return (
        <RoundStopDialog
          {...asked}
          onConfirm={() => void stopping.confirm()}
          onBack={stopping.back}
        />
      );
    if (announced === undefined || announced.id !== round?.id) return null;
    return (
      <RoundCreatedDialog
        expiresAt={announced.expiresAt}
        copied={message.copied}
        mailNotOpened={message.mailNotOpened}
        onCopy={() => void message.copy()}
        onMail={() => void message.mail()}
        onClose={() => setAnnounced(undefined)}
      />
    );
  };

  if (inFront === null || round === null)
    return { owner: undefined, whenComplete: null, dialog: dialog(), created, openedLater };

  const canStillBeSigned = inFront.life === "open" && !isComplete(round);
  const { saved, saving: isSaving, failure } = saving.of(round.id);
  return {
    created,
    openedLater,
    dialog: dialog(),
    owner: yours
      ? {
          action: (
            <RoundOwnerMenu onStopSharing={() => stopping.ask(round.id, isComplete(round))} />
          ),
          foot:
            canStillBeSigned && message.message !== null ? (
              <RoundShareFoot
                leads={isNobodyElseSigned(round)}
                copied={message.copied}
                mailNotOpened={message.mailNotOpened}
                onCopy={() => void message.copy()}
                onMail={() => void message.mail()}
              />
            ) : null,
        }
      : undefined,
    whenComplete: (
      <RoundSaveFoot
        saved={saved}
        saving={isSaving}
        failure={failure ?? opening.failure}
        onSave={() => void saving.save(round.id)}
        onOpen={() => saved && opening.openDocument(saved.id)}
      />
    ),
  };
}
