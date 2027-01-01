//! La pestaña de la Firma en lote mientras se revisa: la lista, si está delante, el documento de la plantilla y el recuadro que vale para todos.

import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { DocumentInHand } from "../documents/document";
import { classify, type NamedFailure } from "../errors/classify";
import type { PageSet, Placement } from "../placement/pageSets";
import type { SigningOrder } from "./flow";
import type {
  MassSigningBackend,
  MassSigningGesture,
  MassSigningList,
  MassSigningOutcome,
  MassSigningReport,
  MassSigningRow,
} from "./massSigning";
import { admittedInOrder } from "./massSigningFolders";

/** En qué punto está la firma de la lista: sin empezar (con el fallo que la devolvió a revisar), en marcha o terminada. */
export type MassSigningRun =
  | { kind: "idle"; failure: NamedFailure | null }
  | {
      kind: "signing";
      /** Lo que ya salió, por documento. */
      outcomes: Readonly<Record<string, MassSigningOutcome>>;
      stopping: boolean;
    }
  | { kind: "finished"; report: MassSigningReport };

const REVIEWING: MassSigningRun = { kind: "idle", failure: null };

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

/** La Firma en lote de la ventana principal: entrar, añadir, cerrar y elegir la plantilla; con `frontHeld` no se pone delante. */
export function useMassSigning(backend: MassSigningBackend, frontHeld?: RefObject<boolean>) {
  const [list, setList] = useState<MassSigningList | null>(null);
  const [active, setActive] = useState(false);
  const [chosenId, setChosenId] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const [run, setRun] = useState<MassSigningRun>(REVIEWING);
  const [busy, setBusy] = useState(false);
  const placement = useRef<Placement | null>(null);
  const idle = run.kind === "idle";

  const listed = useCallback(
    (next: MassSigningList | null) => {
      if (next === null) return;
      setList(next);
      if (!frontHeld?.current) setActive(true);
      setRevision((was) => was + 1);
    },
    [frontHeld],
  );

  const enter = useCallback(
    (gesture: MassSigningGesture) => {
      if (!idle) {
        setBusy(true);
        return;
      }
      setBusy(false);
      const chosen = gesture === "files" ? backend.chooseFiles() : backend.chooseFolder();
      void chosen.then(listed, () => {});
    },
    [backend, listed, idle],
  );

  useEffect(
    () =>
      backend.onDropped(() => {
        if (!idle) {
          setBusy(true);
          return;
        }
        setBusy(false);
        void backend.addDropped().then(listed, () => {});
      }),
    [backend, listed, idle],
  );

  useEffect(
    () =>
      backend.onProgress(({ outcome }) =>
        setRun((was) =>
          was.kind === "signing"
            ? { ...was, outcomes: { ...was.outcomes, [outcome.id]: outcome } }
            : was,
        ),
      ),
    [backend],
  );

  const sign = useCallback(
    async (order: SigningOrder) => {
      setBusy(false);
      setRun({ kind: "signing", outcomes: {}, stopping: false });
      try {
        setRun({ kind: "finished", report: await backend.sign(order) });
      } catch (thrown) {
        const failure = classify(thrown);
        setRun({ kind: "idle", failure: failure.situation === "userCancelled" ? null : failure });
      }
    },
    [backend],
  );

  const mark = useCallback(
    (ids: readonly string[], included: boolean, pages: PageSet | null) =>
      void backend.mark(ids, included, pages).then(
        (next) => setList((was) => (was === null ? null : next)),
        () => {},
      ),
    [backend],
  );

  const chooseDestination = useCallback(
    (pages: PageSet | null) =>
      void backend.chooseDestination(pages).then(
        (next) => next !== null && setList((was) => (was === null ? null : next)),
        () => {},
      ),
    [backend],
  );

  const stop = useCallback(() => {
    setRun((was) => (was.kind === "signing" ? { ...was, stopping: true } : was));
    void backend.stop().catch(() => {});
  }, [backend]);

  const dismissFailure = useCallback(() => setRun(REVIEWING), []);

  const openDestination = useCallback(
    () => void backend.openDestination().catch(() => {}),
    [backend],
  );

  const startAgain = useCallback(() => {
    setRun(REVIEWING);
    setChosenId(null);
    void backend.restart().then(listed, () => {});
  }, [backend, listed]);

  const retry = useCallback(
    (pages: PageSet | null) => {
      void backend.retry(pages).then(
        (next) => {
          setRun(REVIEWING);
          listed(next);
        },
        () => {},
      );
    },
    [backend, listed],
  );

  const close = useCallback(() => {
    setRun(REVIEWING);
    setBusy(false);
    setList(null);
    setActive(false);
    setChosenId(null);
    placement.current = null;
    void backend.restart();
  }, [backend]);

  const admitted = useMemo(() => admittedInOrder(list?.documents ?? []), [list]);
  const templateRow = admitted.find((row) => row.id === chosenId) ?? admitted[0] ?? null;
  const templateId = templateRow?.id ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: otra plantilla, o la pestaña que vuelve delante, reabre el documento con la colocación vigente; la fila revisada de nuevo no.
  const template = useMemo(
    () => (templateRow === null ? null : templateOf(templateRow, placement.current)),
    [templateId, active],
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
    template,
    templateRow,
    chooseTemplate: setChosenId,
    place,
    mark,
    chooseDestination,
    revision,
    setList,
    run,
    sign,
    stop,
    dismissFailure,
    openDestination,
    startAgain,
    retry,
    /** Se intentó entrar con la firma en marcha o su resultado delante. */
    busy,
  };
}

/** Lo que entrega la Firma en lote de la ventana principal. */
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
