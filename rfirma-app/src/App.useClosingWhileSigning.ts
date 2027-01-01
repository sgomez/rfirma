//! Cerrar la pestaña o la ventana con una firma en marcha que no es del ciclo local, como la Firma en lote: la pregunta, y el cierre que espera a que acabe lo que está a medias.

import { useCallback, useEffect, useRef, useState } from "react";
import type { WindowClosing } from "./shell/windowClosing";

type Closing = "tab" | "window";

interface RunningSignature {
  running: boolean;
  /** Pide que pare; puede tardar. */
  stop: () => void;
  /** Cierra su pestaña. */
  close: () => void;
  /** Si al acabar ha quedado algo que la persona tiene que ver antes de cerrar. */
  hasSomethingToTell?: boolean;
}

export function useClosingWhileSigning(
  { running, stop, close, hasSomethingToTell = false }: RunningSignature,
  windowClosing: WindowClosing,
) {
  const [asking, setAsking] = useState<Closing | null>(null);
  const waiting = useRef<Closing | null>(null);
  const runningNow = useRef(running);
  runningNow.current = running;

  useEffect(
    () =>
      windowClosing.onRequested(() => {
        if (waiting.current !== null) return true;
        if (!runningNow.current) return false;
        setAsking("window");
        return true;
      }),
    [windowClosing],
  );

  const finish = useCallback(() => {
    const closing = waiting.current;
    waiting.current = null;
    if (closing === "window") windowClosing.close();
    else if (closing === "tab") close();
  }, [close, windowClosing]);
  useEffect(() => {
    if (running) return;
    if (hasSomethingToTell) waiting.current = null;
    else finish();
  }, [running, hasSomethingToTell, finish]);

  return {
    asking: asking !== null,
    closeTab: useCallback(() => (running ? setAsking("tab") : close()), [running, close]),
    stopAndClose: () => {
      waiting.current = asking;
      setAsking(null);
      if (running) stop();
      else finish();
    },
    keepSigning: () => setAsking(null),
  };
}
