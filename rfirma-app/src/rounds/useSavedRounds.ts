//! Los PDF firmados por todos que se han guardado desde esta ventana, y por qué no se ha podido.

import { useState } from "react";
import { classify, type NamedFailure } from "../errors/classify";
import type { RoundsBackend, SavedRound } from "./round";

interface Saving {
  saved: SavedRound | null;
  saving: boolean;
  failure: NamedFailure | null;
}

const UNSAVED: Saving = { saved: null, saving: false, failure: null };

export function useSavedRounds(rounds: RoundsBackend) {
  const [byId, setById] = useState<Readonly<Record<string, Saving>>>({});
  const note = (id: string, change: Partial<Saving>) =>
    setById((was) => ({ ...was, [id]: { ...(was[id] ?? UNSAVED), ...change } }));

  return {
    of: (id: string) => byId[id] ?? UNSAVED,
    save: async (id: string) => {
      note(id, { saving: true, failure: null });
      try {
        const saved = await rounds.save(id);
        note(id, saved === null ? { saving: false } : { saving: false, saved });
      } catch (thrown) {
        note(id, { saving: false, failure: classify(thrown) });
      }
    },
  };
}
