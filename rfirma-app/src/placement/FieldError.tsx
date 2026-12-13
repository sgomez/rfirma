//! El aviso, junto a un control del panel, de lo que impide firmar.

import type { ReactNode } from "react";
import { Icon } from "../design-system/icons";
import "./FieldError.css";

export function FieldError({ children }: { children: ReactNode }) {
  return (
    <p className="panel__field-error">
      <Icon name="warning" size={15} />
      <span className="rf-body">{children}</span>
    </p>
  );
}
