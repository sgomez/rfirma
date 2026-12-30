//! El aviso de una línea de lo que impide seguir en la columna de una firma conjunta.

import type { ReactNode } from "react";

export function RoundTrouble({ children }: { children: ReactNode }) {
  return (
    <span className="rf-caption round-trouble" role="alert">
      {children}
    </span>
  );
}
