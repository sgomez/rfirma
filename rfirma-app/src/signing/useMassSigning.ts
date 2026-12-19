//! La pestaña de la Firma masiva mientras se revisa: la lista, si está delante, el documento de la plantilla y el recuadro que vale para todos.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { DocumentInHand } from "../documents/document";
import type { PageSet, Placement } from "../placement/pageSets";
import type { MassSigningView } from "./MassSigningCenter";
import type {
  MassSigningBackend,
  MassSigningGesture,
  MassSigningList,
  MassSigningRow,
} from "./massSigning";

function templateOf(row: MassSigningRow, placement: Placement | null): DocumentInHand {
  return {
    id: row.id,
    name: row.name,
    badge: row.previousSignatures ? "Signed" : "Unsigned",
    modified: null,
    placement,
    remembered: false,
  };
}

/** La Firma masiva de la ventana principal: entrar, añadir, cerrar y elegir la plantilla. */
export function useMassSigning(backend: MassSigningBackend) {
  const [list, setList] = useState<MassSigningList | null>(null);
  const [active, setActive] = useState(false);
  const [chosenId, setChosenId] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const [view, setView] = useState<MassSigningView>("documents");
  const placement = useRef<Placement | null>(null);

  const listed = useCallback((next: MassSigningList | null) => {
    if (next === null) return;
    setList(next);
    setActive(true);
    setRevision((was) => was + 1);
  }, []);

  const enter = useCallback(
    (gesture: MassSigningGesture) => {
      const chosen = gesture === "files" ? backend.chooseFiles() : backend.chooseFolder();
      void chosen.then(listed, () => {});
    },
    [backend, listed],
  );

  useEffect(
    () => backend.onDropped(() => void backend.addDropped().then(listed, () => {})),
    [backend, listed],
  );

  const close = useCallback(() => {
    setList(null);
    setActive(false);
    setChosenId(null);
    setView("documents");
    placement.current = null;
    void backend.restart();
  }, [backend]);

  const admitted = useMemo(
    () => list?.documents.filter((row) => row.refusal === null) ?? [],
    [list],
  );
  const templateRow = admitted.find((row) => row.id === chosenId) ?? admitted[0] ?? null;
  const templateId = templateRow?.id ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: otra plantilla es otro documento delante; la fila revisada de nuevo no lo es.
  const template = useMemo(
    () => (templateRow === null ? null : templateOf(templateRow, placement.current)),
    [templateId],
  );

  const place = useCallback((next: Placement | null) => {
    placement.current = next;
  }, []);

  return {
    list,
    active,
    show: useCallback(() => setActive(true), []),
    hide: useCallback(() => setActive(false), []),
    enter,
    close,
    view,
    setView,
    template,
    templateRow,
    chooseTemplate: setChosenId,
    place,
    revision,
    setList,
  };
}

/** Lo que entrega la Firma masiva de la ventana principal. */
export type MassSigning = ReturnType<typeof useMassSigning>;

/** Vuelve a revisar la lista cada vez que cambian sus documentos o las páginas de la firma visible. */
export function useMassSigningReview(
  backend: MassSigningBackend,
  mass: Pick<MassSigning, "list" | "revision" | "setList">,
  pages: PageSet | null,
) {
  const open = mass.list !== null;
  const pagesKey = JSON.stringify(pages);
  const { revision, setList } = mass;
  // biome-ignore lint/correctness/useExhaustiveDependencies: las páginas se comparan por su texto, no por su identidad.
  useEffect(() => {
    if (!open) return;
    let current = true;
    void backend.review(pages).then((next) => {
      if (current) setList((was) => (was === null ? null : next));
    });
    return () => {
      current = false;
    };
  }, [backend, open, pagesKey, revision, setList]);
}
