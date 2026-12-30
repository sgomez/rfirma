//! La lista de las firmas conjuntas que recuerda este equipo, y el puerto con el que se crean, abren y olvidan sin que se quede atrás.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Freshness } from "./freshness";
import {
  isNoLongerShared,
  type RememberedRound,
  type RoundSigningResult,
  type RoundsBackend,
  type SharedRound,
} from "./round";
import { type Clock, type LookAgain, useFreshness } from "./useFreshness";
import { type UnattendedNotices, useUnattendedNotices } from "./useUnattendedNotices";

export interface RoundList {
  rounds: readonly RememberedRound[];
  unattended: UnattendedNotices;
  /** El mismo puerto, que vuelve a leer la lista tras cada orden que la cambia. */
  backend: RoundsBackend;
  /** De cuándo es lo que se ve de cada una. */
  freshness: Readonly<Record<string, Freshness>>;
  now: Date;
  clock: Clock;
  /** «Actualizar»: las consulta todas o, si esa no está en la lista, la vuelve a leer. */
  update: (id: string, lookAgain: LookAgain) => Promise<void>;
}

export function useRoundList(source: RoundsBackend, clock: Clock): RoundList {
  const [rounds, setRounds] = useState<readonly RememberedRound[]>([]);
  const { unattended, hear, startReading } = useUnattendedNotices();
  const { byId: freshness, now, noteRead, update } = useFreshness(source, clock);
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    latest.current += 1;
    const mine = latest.current;
    const listed = await source.list().catch(() => null);
    if (listed !== null && mine === latest.current) setRounds(listed);
  }, [source]);

  useEffect(() => {
    void refresh();
    return source.onChanged((remembered) => {
      hear(remembered);
      void refresh();
    });
  }, [source, refresh, hear]);

  const backend = useMemo((): RoundsBackend => {
    const noted = <T>(order: Promise<T>) => order.finally(() => void refresh());
    const reading = async <T>(
      order: Promise<T>,
      roundIn: (result: T) => SharedRound,
      asked?: string,
    ) => {
      const attend = startReading();
      try {
        const result = await noted(order);
        const { id } = roundIn(result);
        setRounds((was) => was.map((one) => (one.id === id ? { ...one, news: false } : one)));
        attend(id);
        noteRead(id);
        return result;
      } catch (thrown) {
        if (asked !== undefined && isNoLongerShared(thrown)) attend(asked);
        throw thrown;
      }
    };
    const itself = (round: SharedRound) => round;
    const after = ({ round }: RoundSigningResult) => round;
    return {
      ...source,
      create: (...order) => noted(source.create(...order)),
      open: (text) => reading(source.open(text), itself),
      openAgain: (id) => reading(source.openAgain(id), itself, id),
      lookAgain: (id) => reading(source.lookAgain(id), itself, id),
      participant: (...asked) => noted(source.participant(...asked)),
      sign: (order, ...rest) => reading(source.sign(order, ...rest), after, order.document),
      checkSignature: (id) => reading(source.checkSignature(id), after, id),
      forget: (id) => noted(source.forget(id)),
      stopSharing: (id) => noted(source.stopSharing(id)),
    };
  }, [source, refresh, startReading, noteRead]);

  return {
    rounds,
    unattended,
    backend,
    freshness,
    now,
    clock,
    update: (id, lookAgain) =>
      update(
        id,
        rounds.some((round) => round.id === id),
        lookAgain,
      ),
  };
}
