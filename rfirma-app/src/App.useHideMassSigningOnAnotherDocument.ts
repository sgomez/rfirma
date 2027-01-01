//! Un documento traído delante, abierto, soltado o elegido, quita de delante la Firma en lote, salvo mientras firma.

import { useEffect, useRef } from "react";
import type { Documents } from "./documents/useDocuments";

export function useHideMassSigningOnAnotherDocument(
  documents: Documents,
  hideable: boolean,
  hide: () => void,
) {
  const { broughtToFront, active, reopen } = documents;
  const seen = useRef({ times: broughtToFront, id: active?.id ?? null });
  useEffect(() => {
    const before = seen.current;
    const id = active?.id ?? null;
    seen.current = { times: broughtToFront, id };
    if (!hideable || id === null || before.times === broughtToFront) return;
    hide();
    if (before.id === id) reopen();
  }, [broughtToFront, active, hideable, hide, reopen]);
}
