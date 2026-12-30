//! La lista de las firmas conjuntas que recuerda este equipo, y el puerto con el que se crean, abren y olvidan sin que se quede atrás.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  isNoLongerShared,
  type RememberedRound,
  type RoundSigningResult,
  type RoundsBackend,
  type SharedRound,
} from "./round";
import { type UnattendedNotices, useUnattendedNotices } from "./useUnattendedNotices";

export interface RoundList {
  rounds: readonly RememberedRound[];
  unattended: UnattendedNotices;
  /** El mismo puerto, que vuelve a leer la lista tras cada orden que la cambia. */
  backend: RoundsBackend;
}

export function useRoundList(source: RoundsBackend): RoundList {
  const [rounds, setRounds] = useState<readonly RememberedRound[]>([]);
  const { unattended, hear, startReading } = useUnattendedNotices();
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
  }, [source, refresh, startReading]);

  return { rounds, unattended, backend };
}
