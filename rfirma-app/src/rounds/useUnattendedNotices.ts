//! Los avisos de cambio de las firmas conjuntas que ninguna lectura ha atendido todavía.

import { useCallback, useRef, useState } from "react";
import type { RememberedRound } from "./round";

/** El número del último aviso sin atender de cada una, por su asa. */
export type UnattendedNotices = Readonly<Record<string, number>>;

export function useUnattendedNotices() {
  const [unattended, setUnattended] = useState<UnattendedNotices>({});
  const noticeCount = useRef(0);

  const hear = useCallback((remembered: readonly RememberedRound[]) => {
    noticeCount.current += 1;
    const notice = noticeCount.current;
    const changed = remembered.filter(({ news }) => news).map(({ id }) => [id, notice]);
    setUnattended((was) => ({ ...was, ...Object.fromEntries(changed) }));
  }, []);

  /** Se llama al empezar a leer, y da con qué atender lo oído hasta entonces. */
  const startReading = useCallback(() => {
    const heard = noticeCount.current;
    return (id: string) =>
      setUnattended((was) => {
        const { [id]: notice, ...rest } = was;
        return notice === undefined || notice > heard ? was : rest;
      });
  }, []);

  return { unattended, hear, startReading };
}
