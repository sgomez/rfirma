//! De cuándo es lo que se ve de cada firma conjunta, y las consultas que lo ponen al día: la de volver a la ventana y la que pide la persona.

import { useCallback, useEffect, useRef, useState } from "react";
import { answeredWith, type Clock, type Freshness, knownAt } from "./freshness";
import { type CheckedRound, type RoundsBackend, whyNotChecked } from "./round";
import type { ReadRound, useUnattendedNotices } from "./useUnattendedNotices";

/** Al volver a la ventana no se consulta si la última consulta empezó hace menos. */
const REST_BETWEEN_CHECKS_MS = 30_000;

/** Cómo se lee una abierta para ponerla al día. */
export interface Readers {
  /** La que está en la lista. */
  openAgain: ReadRound;
  /** La que no se recuerda. */
  lookAgain: ReadRound;
}

type Notices = Pick<ReturnType<typeof useUnattendedNotices>, "isUnattended" | "catchUp">;

interface Known {
  byId: Readonly<Record<string, Freshness>>;
  /** La hora del equipo la última vez que se supo algo o se volvió a la ventana. */
  now: Date;
}

export function useFreshness(
  source: RoundsBackend,
  clock: Clock,
  { isUnattended, catchUp }: Notices,
) {
  const [{ byId, now }, setKnown] = useState<Known>(() => ({
    byId: {},
    now: clock(),
  }));
  // El backend consulta al arrancar, a la vez que se abre la ventana.
  const lastStart = useRef(now.getTime());

  const noteKnown = useCallback(
    (ids: readonly string[]) => {
      const at = clock();
      setKnown((was) => ({
        now: at,
        byId: {
          ...was.byId,
          ...Object.fromEntries(ids.map((id) => [id, knownAt(was.byId[id], at)])),
        },
      }));
    },
    [clock],
  );

  const noteChecked = useCallback(
    (rounds: readonly CheckedRound[]) => {
      const upToDate = rounds.filter(
        ({ id, outcome }) => outcome === "checked" && !isUnattended(id),
      );
      noteKnown(upToDate.map(({ id }) => id));
    },
    [noteKnown, isUnattended],
  );

  const check = useCallback(async () => {
    const checked = await source.check();
    noteChecked(checked);
    return checked;
  }, [source, noteChecked]);

  useEffect(
    () =>
      source.onChecking(() => {
        lastStart.current = clock().getTime();
      }),
    [source, clock],
  );
  useEffect(() => source.onChecked(noteChecked), [source, noteChecked]);

  useEffect(() => {
    const onFocus = () => {
      noteKnown([]);
      const elapsed = clock().getTime() - lastStart.current;
      if (elapsed >= 0 && elapsed < REST_BETWEEN_CHECKS_MS) return;
      void check().catch(() => {});
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [clock, check, noteKnown]);

  const change = (id: string, step: (was: Freshness, now: Date) => Freshness) => {
    const at = clock();
    setKnown((was) => {
      const known = was.byId[id];
      return known === undefined ? was : { now: at, byId: { ...was.byId, [id]: step(known, at) } };
    });
  };

  const outcomeOf = async (id: string, isListed: boolean, read: Readers) => {
    const checked = isListed ? (await check()).find((round) => round.id === id) : undefined;
    if (checked === undefined) {
      await read.lookAgain(id);
      return "checked";
    }
    if (checked.outcome === "checked" && isUnattended(id)) await catchUp(id, read.openAgain);
    return checked.outcome;
  };

  return {
    byId,
    now,
    noteRead: useCallback((id: string) => noteKnown([id]), [noteKnown]),
    update: async (id: string, isListed: boolean, read: Readers) => {
      change(id, (was) => ({ ...was, asked: "updating" }));
      const outcome = await outcomeOf(id, isListed, read).catch(whyNotChecked);
      change(id, (was, at) => answeredWith(was, outcome, at));
    },
  };
}
