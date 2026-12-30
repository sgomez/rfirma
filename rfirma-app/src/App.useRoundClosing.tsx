//! Cerrar la pestaña o la ventana mientras se firma un documento compartido, sin dejar el turno cogido: se pregunta, y se cierra cuando la firma ha acabado bien o el turno está libre.

import { type ReactNode, useEffect, useRef } from "react";
import { useClosingWhileSigning } from "./App.useClosingWhileSigning";
import { RoundCloseDialog } from "./rounds/RoundCloseDialog";
import type { RoundsInHand } from "./rounds/useRoundsInHand";
import type { WindowClosing } from "./shell/windowClosing";

interface RoundClosing {
  dialog: ReactNode;
  closeTab: (id: string) => void;
}

export function useRoundClosing(
  { signing, byId, stopWaiting }: RoundsInHand,
  close: (id: string) => void,
  windowClosing: WindowClosing,
): RoundClosing {
  const last = useRef<string | null>(null);
  if (signing !== null) last.current = signing.id;
  const lastId = last.current;
  const step = signing?.round.step ?? null;

  const closing = useClosingWhileSigning(
    {
      running: signing !== null,
      stop: () => {
        if (lastId !== null && step === "waitingForTurn") stopWaiting(lastId);
      },
      close: () => {
        if (lastId !== null) close(lastId);
      },
      hasSomethingToTell: lastId !== null && byId[lastId]?.notice != null,
    },
    windowClosing,
  );

  const { keepSigning } = closing;
  // biome-ignore lint/correctness/useExhaustiveDependencies: solo al acabar la firma, y no en cada pintada.
  useEffect(() => {
    if (step === null) keepSigning();
  }, [step]);

  return {
    dialog:
      closing.asking && step !== null ? (
        <RoundCloseDialog
          step={step}
          onClose={closing.stopAndClose}
          onKeepSigning={closing.keepSigning}
        />
      ) : null,
    closeTab: (id) => (id === signing?.id ? closing.closeTab() : close(id)),
  };
}
