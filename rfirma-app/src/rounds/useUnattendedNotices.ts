//! Los avisos de cambio de las firmas conjuntas que ninguna lectura ha atendido todavía, y la lectura que los atiende.

import { useCallback, useRef, useState } from "react";
import type { RememberedRound } from "./round";

/** El número del último aviso sin atender de cada una, por su asa. */
export type UnattendedNotices = Readonly<Record<string, number>>;

/** Lee una abierta y la pone al día. */
export type ReadRound = (id: string) => Promise<void>;

export function useUnattendedNotices() {
  const [unattended, setUnattended] = useState<UnattendedNotices>({});
  const now = useRef(unattended);
  const noticeCount = useRef(0);
  const readings = useRef(new Map<string, Promise<void>>());

  const change = useCallback((next: UnattendedNotices) => {
    now.current = next;
    setUnattended(next);
  }, []);

  const hear = useCallback(
    (remembered: readonly RememberedRound[]) => {
      noticeCount.current += 1;
      const notice = noticeCount.current;
      const changed = remembered.filter(({ news }) => news).map(({ id }) => [id, notice]);
      change({ ...now.current, ...Object.fromEntries(changed) });
    },
    [change],
  );

  /** Se llama al empezar a leer, y da con qué atender lo oído hasta entonces. */
  const startReading = useCallback(() => {
    const heard = noticeCount.current;
    return (id: string) => {
      const { [id]: notice, ...rest } = now.current;
      if (notice !== undefined && notice <= heard) change(rest);
    };
  }, [change]);

  const isUnattended = useCallback((id: string) => now.current[id] !== undefined, []);

  /** Lee lo que ha cambiado, o se une a la lectura en marcha; otra vez, solo si mientras tanto llega otro aviso. */
  const catchUp = useCallback((id: string, read: ReadRound): Promise<void> => {
    const running = readings.current.get(id);
    if (running !== undefined) return running;
    const readUntilAttended = async (): Promise<void> => {
      const notice = now.current[id];
      const hasNewerNotice = () => now.current[id] !== undefined && now.current[id] !== notice;
      await read(id).catch((thrown) => {
        if (!hasNewerNotice()) throw thrown;
      });
      if (hasNewerNotice()) await readUntilAttended();
    };
    const reading = readUntilAttended().finally(() => readings.current.delete(id));
    readings.current.set(id, reading);
    return reading;
  }, []);

  return { unattended, hear, startReading, isUnattended, catchUp };
}
