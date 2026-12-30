//! La lista de las firmas conjuntas que recuerda este equipo, y el puerto con el que se crean, abren y olvidan sin que se quede atrás.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { RememberedRound, RoundsBackend, SharedRound } from "./round";

export interface RoundList {
  rounds: readonly RememberedRound[];
  /** El mismo puerto, que vuelve a leer la lista tras cada orden que la cambia. */
  backend: RoundsBackend;
}

export function useRoundList(source: RoundsBackend): RoundList {
  const [rounds, setRounds] = useState<readonly RememberedRound[]>([]);
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    latest.current += 1;
    const mine = latest.current;
    const listed = await source.list().catch(() => null);
    if (listed !== null && mine === latest.current) setRounds(listed);
  }, [source]);

  useEffect(() => {
    void refresh();
    return source.onChanged(() => void refresh());
  }, [source, refresh]);

  const backend = useMemo((): RoundsBackend => {
    const noted = <T>(order: Promise<T>) => order.finally(() => void refresh());
    const asRead = (round: SharedRound) => {
      setRounds((was) => was.map((one) => (one.id === round.id ? { ...one, news: false } : one)));
      return round;
    };
    return {
      ...source,
      create: (...order) => noted(source.create(...order)),
      open: (text) => noted(source.open(text)).then(asRead),
      openAgain: (id) => noted(source.openAgain(id)).then(asRead),
      lookAgain: (id) => noted(source.lookAgain(id)).then(asRead),
      participant: (...asked) => noted(source.participant(...asked)),
      sign: (...order) => noted(source.sign(...order)),
      checkSignature: (id) => noted(source.checkSignature(id)),
      forget: (id) => noted(source.forget(id)),
      stopSharing: (id) => noted(source.stopSharing(id)),
    };
  }, [source, refresh]);

  return { rounds, backend };
}
