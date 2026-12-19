//! Cerrar la pestaña o la ventana con la Firma masiva en marcha: la pregunta, y el cierre que espera a que acabe el documento en curso.

import { useCallback, useEffect, useRef, useState } from "react";
import type { WindowClosing } from "./shell/windowClosing";
import type { MassSigning } from "./signing/useMassSigning";

type Closing = "tab" | "window";

export function useMassSigningClosing(
  mass: Pick<MassSigning, "run" | "stop" | "close">,
  windowClosing: WindowClosing,
) {
  const [asking, setAsking] = useState<Closing | null>(null);
  const waiting = useRef<Closing | null>(null);
  const running = mass.run.kind === "signing";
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

  const { close } = mass;
  const finish = useCallback(() => {
    const closing = waiting.current;
    waiting.current = null;
    if (closing === "window") windowClosing.close();
    else if (closing === "tab") close();
  }, [close, windowClosing]);
  useEffect(() => {
    if (!running) finish();
  }, [running, finish]);

  return {
    asking: asking !== null,
    closeTab: useCallback(() => (running ? setAsking("tab") : close()), [running, close]),
    stopAndClose: () => {
      waiting.current = asking;
      setAsking(null);
      if (running) mass.stop();
      else finish();
    },
    keepSigning: () => setAsking(null),
  };
}
