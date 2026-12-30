//! Dejar de compartir un documento: se pregunta, se entra en Google si hace falta y se borra.

import { useRef, useState } from "react";
import { classify, type NamedFailure } from "../errors/classify";
import type { GoogleAccount } from "./googleAccount";
import type { StopStage } from "./RoundStopDialog";
import type { RoundsBackend } from "./round";

interface Asked {
  id: string;
  complete: boolean;
  stage: StopStage;
  failure: NamedFailure | null;
}

export function useStopSharing(
  rounds: RoundsBackend,
  google: GoogleAccount,
  onStopped: (id: string) => void,
) {
  const [asked, setAsked] = useState<Asked | null>(null);
  const turns = useRef(0);

  const change = (next: Partial<Asked>) => setAsked((was) => was && { ...was, ...next });

  const stop = async (id: string, isCurrent: () => boolean) => {
    const signIn = async () => {
      change({ stage: "google" });
      return (await google.signIn()) !== "signedOut" && isCurrent();
    };
    const erase = () => {
      change({ stage: "stopping" });
      return rounds.stopSharing(id);
    };
    if ((await google.read()) === "signedOut" && !(await signIn())) return false;
    try {
      await erase();
    } catch (thrown) {
      if (classify(thrown).situation !== "googleSessionNeeded") throw thrown;
      if (!(await signIn())) return false;
      await erase();
    }
    return true;
  };

  return {
    asked,
    ask: (id: string, complete: boolean) =>
      setAsked({ id, complete, stage: "asking", failure: null }),
    back: () => {
      turns.current += 1;
      if (asked?.stage === "google") void google.cancelSignIn().catch(() => {});
      setAsked(null);
    },
    confirm: async () => {
      if (asked === null) return;
      turns.current += 1;
      const turn = turns.current;
      const isCurrent = () => turn === turns.current;
      change({ failure: null });
      try {
        const stopped = await stop(asked.id, isCurrent);
        if (!isCurrent()) return;
        if (!stopped) return change({ stage: "asking" });
        setAsked(null);
        onStopped(asked.id);
      } catch (thrown) {
        if (isCurrent()) change({ stage: "asking", failure: classify(thrown) });
      }
    },
  };
}
