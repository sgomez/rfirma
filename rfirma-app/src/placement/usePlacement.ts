//! El estado de la colocación de la firma visible: el recuadro, lo que recuerda cada modo de páginas, el modo activo, la página a la vista y lo tecleado en «Varias», repuestos solos al cambiar de documento; mide con la posición estándar que se le pasa y no conoce el PDF.

import { useCallback, useEffect, useMemo, useState } from "react";
import {
  activating,
  firstSealedPage,
  insidePage,
  movingTo,
  type PageMode,
  type PageSet,
  type Placement,
  type Placing,
  pagesOf,
  placementOf,
  placingFrom,
  sealedPages,
  sealingAt,
  storing,
  type UserSpaceRect,
  unsealingAt,
} from "./pageSets";
import {
  fieldTroubleOf,
  pageActionOf,
  pagesEchoOf,
  typedPagesOf,
  typedTextOf,
} from "./placementField";

/** La posición estándar del recuadro en una página del documento. */
export type StandardRectOn = (page: number) => Promise<UserSpaceRect>;

/** Los límites de una página del documento, en espacio de usuario. */
export type PageBoundsOn = (page: number) => Promise<UserSpaceRect>;

/** El documento que se tiene delante; cada valor nuevo es otro documento, o el mismo vuelto a abrir. */
export interface PlacedDocument {
  placement: Placement | null;
  pageCount: number;
}

interface PlacementOptions {
  /** `null` cuando no hay documento delante. */
  document: PlacedDocument | null;
  /** `null` cuando no hay documento que medir. */
  standardRectOn: StandardRectOn | null;
  /** `null` cuando no hay documento que medir. */
  pageBoundsOn: PageBoundsOn | null;
  onChange?: (placement: Placement | null) => unknown;
  /** Contra cuántas páginas se valida «Varias», si no son las del documento delante. */
  fieldPageCount?: number | null;
}

/**
 * Lo tecleado en «Varias» y el conjunto que dice. Se reescribe solo cuando el
 * conjunto de «Varias» cambia **desde fuera** —el botón de la página, un trazo
 * en el visor—: lo que se teclea no se reformatea bajo los dedos.
 */
interface Typed {
  text: string;
  pages: PageSet | null;
}

interface Front {
  document: PlacedDocument | null;
  placing: Placing;
  viewedPage: number;
  typed: Typed;
}

function typedOf(pages: PageSet | null, pageCount: number): Typed {
  return { text: typedTextOf(pages, pageCount), pages };
}

function frontOf(document: PlacedDocument | null): Front {
  const saved = document?.placement ?? null;
  const pageCount = document?.pageCount ?? 0;
  const placing = placingFrom(saved, pageCount);
  return {
    document,
    placing,
    viewedPage: firstSealedPage(saved, pageCount) ?? 1,
    typed: typedOf(placing.sets.these, pageCount),
  };
}

function inStep(front: Front): Front {
  const these = front.placing.sets.these;
  if (these === front.typed.pages) return front;
  return { ...front, typed: typedOf(these, front.document?.pageCount ?? 0) };
}

function onlySealedPage(placing: Placing, pageCount: number): number | null {
  const pages = pagesOf(placing.sets, placing.mode);
  const sealed = pages === null ? [] : sealedPages(pages, pageCount);
  const only = sealed.length === 1 ? (sealed[0] ?? null) : null;
  return only !== null && only <= pageCount ? only : null;
}

/** La colocación de la firma visible y las órdenes que la cambian. */
export function usePlacement({
  document,
  standardRectOn,
  pageBoundsOn,
  onChange,
  fieldPageCount = null,
}: PlacementOptions) {
  const [front, setFront] = useState(() => frontOf(document));
  const current = inStep(front.document === document ? front : frontOf(document));
  if (current !== front) setFront(current);
  const { placing, viewedPage, typed } = current;
  const pageCount = document?.pageCount ?? 0;
  const fieldCount = fieldPageCount ?? pageCount;
  const pageMode = placing.mode;
  const placement = useMemo(() => placementOf(placing.rect, placing.sets, placing.mode), [placing]);
  const rangeError = fieldTroubleOf(typed.text, pageMode, fieldCount);
  const pagesEcho = pagesEchoOf(typed.text, pageMode, pageCount);
  const pageAction = pageActionOf(placement, pageMode, viewedPage, rangeError, pageCount);

  const viewPage = useCallback((page: number) => {
    setFront((was) => ({ ...was, viewedPage: page }));
  }, []);

  const apply = useCallback(
    (next: Placing) => {
      setFront((was) => ({ ...was, placing: next }));
      onChange?.(placementOf(next.rect, next.sets, next.mode));
    },
    [onChange],
  );

  useEffect(() => {
    const page = onlySealedPage(placing, pageCount);
    if (placing.rect === null || page === null || pageBoundsOn === null) return;
    const rect = placing.rect;
    let stale = false;
    void pageBoundsOn(page).then((bounds) => {
      const inside = insidePage(rect, bounds);
      if (!stale && inside !== rect) apply(movingTo(placing, inside));
    });
    return () => {
      stale = true;
    };
  }, [placing, pageCount, pageBoundsOn, apply]);

  const placeStandard = useCallback(
    async (next: Placing) => {
      const pages = pagesOf(next.sets, next.mode);
      if (next.rect !== null || pages === null || standardRectOn === null) return apply(next);
      const first = sealedPages(pages, pageCount).find((page) => page <= pageCount) ?? 1;
      apply({ ...next, rect: await standardRectOn(first) });
    },
    [apply, standardRectOn, pageCount],
  );

  const moveBox = useCallback(
    (rect: UserSpaceRect) => apply(movingTo(placing, rect)),
    [apply, placing],
  );

  const sealPage = useCallback(
    (rect: UserSpaceRect, page: number) => apply(sealingAt(placing, page, rect, pageCount)),
    [apply, placing, pageCount],
  );

  const unsealPage = useCallback(
    (page: number) => {
      const next = unsealingAt(placing, page, pageCount);
      if (next !== placing) apply(next);
    },
    [apply, placing, pageCount],
  );

  /** El botón «Ponerla aquí»: sin recuadro a la vista, nace en la posición estándar de la página. */
  const sealViewedPage = useCallback(() => {
    if (placement !== null) return sealPage(placement.rect, viewedPage);
    if (standardRectOn === null) return;
    void standardRectOn(viewedPage).then((rect) => sealPage(rect, viewedPage));
  }, [placement, standardRectOn, viewedPage, sealPage]);

  const unsealViewedPage = useCallback(() => unsealPage(viewedPage), [unsealPage, viewedPage]);

  const choosePages = useCallback(
    (pages: PageSet | null) => {
      void placeStandard({
        ...placing,
        sets: storing(placing.sets, placing.mode, pages, pageCount),
      });
    },
    [placeStandard, placing, pageCount],
  );

  /** Lo tecleado en «Varias»: lo que no nombra páginas se queda en el campo y no se aplica. */
  const typePages = useCallback(
    (text: string) => {
      const pages = typedPagesOf(text, fieldCount);
      setFront((was) => ({ ...was, typed: { text, pages: pages ?? was.typed.pages } }));
      if (pages !== null) choosePages(pages);
    },
    [choosePages, fieldCount],
  );

  const changePageMode = useCallback(
    (mode: PageMode) => {
      const previous = pagesOf(placing.sets, placing.mode);
      void placeStandard({
        rect: placing.rect,
        sets: activating(placing.sets, mode, previous, pageCount, viewedPage),
        mode,
      });
    },
    [placeStandard, placing, pageCount, viewedPage],
  );

  const placeOnViewedPage = useCallback(() => {
    const page = Math.min(Math.max(viewedPage, 1), Math.max(pageCount, 1));
    const sets = activating(placing.sets, placing.mode, null, pageCount, page);
    const pages = pagesOf(sets, placing.mode);
    void placeStandard({
      ...placing,
      sets: pages === null ? storing(sets, placing.mode, { only: [page] }, pageCount) : sets,
    });
  }, [placeStandard, placing, pageCount, viewedPage]);

  return {
    placing,
    pageMode,
    placement,
    viewedPage,
    pagesText: typed.text,
    rangeError,
    pagesEcho,
    pageAction,
    viewPage,
    moveBox,
    sealPage,
    unsealPage,
    sealViewedPage,
    unsealViewedPage,
    choosePages,
    typePages,
    changePageMode,
    placeOnViewedPage,
  };
}

/** Todo lo que entrega el estado de la colocación. */
export type PlacementState = ReturnType<typeof usePlacement>;
