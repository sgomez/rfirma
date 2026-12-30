//! El mensaje que se pega para abrir una firma conjunta: se abre en cuanto lleva un enlace, y solo cuenta lo último que se pegó.

import { useEffect, useRef, useState } from "react";
import { classify, type NamedFailure } from "../errors/classify";
import type { SharedRound } from "./round";

/** Por dónde va lo pegado. */
export type PastedStage =
  | { kind: "writing" }
  | { kind: "opening" }
  | { kind: "failed"; failure: NamedFailure };

export interface PastedLink {
  text: string;
  stage: PastedStage;
  write: (text: string) => void;
  retry: () => void;
}

/** Lo que tarda en saberse que no hay enlace; hasta entonces no se quita el campo a quien escribe. */
const OPENING_SHOWS_AFTER_MS = 150;

const WRITING: PastedStage = { kind: "writing" };

export function usePastedLink(
  open: (text: string) => Promise<SharedRound>,
  onOpened: (round: SharedRound) => void,
): PastedLink {
  const [text, setText] = useState("");
  const [stage, setStage] = useState<PastedStage>(WRITING);
  const latest = useRef(0);

  useEffect(
    () => () => {
      latest.current += 1;
    },
    [],
  );

  const attempt = async (pasted: string) => {
    latest.current += 1;
    const mine = latest.current;
    const unlessSuperseded = (then: () => void) => {
      if (mine === latest.current) then();
    };
    const showOpening = setTimeout(
      () => unlessSuperseded(() => setStage({ kind: "opening" })),
      OPENING_SHOWS_AFTER_MS,
    );
    try {
      const round = await open(pasted);
      unlessSuperseded(() => onOpened(round));
    } catch (thrown) {
      unlessSuperseded(() => setStage({ kind: "failed", failure: classify(thrown) }));
    } finally {
      clearTimeout(showOpening);
    }
  };

  return {
    text,
    stage,
    write: (next) => {
      setText(next);
      if (next.trim() !== "") {
        void attempt(next);
        return;
      }
      latest.current += 1;
      setStage(WRITING);
    },
    retry: () => {
      setStage({ kind: "opening" });
      void attempt(text);
    },
  };
}
