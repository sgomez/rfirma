//! El centro de la ventana con la columna de una firma conjunta a la izquierda del visor, o el visor solo, sin volver a montarlo.

import type { ReactNode } from "react";
import "../signing/MassSigningCenter.css";
import "./RoundColumn.css";

export function RoundFrame({ column, children }: { column: ReactNode; children: ReactNode }) {
  const split = column !== null;
  return (
    <div className={split ? "mass-signing mass-signing--split" : "round-frame"}>
      {column}
      <div className={split ? "mass-signing__viewer" : undefined}>{children}</div>
    </div>
  );
}
