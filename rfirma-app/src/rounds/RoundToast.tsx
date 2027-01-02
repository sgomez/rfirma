//! El aviso flotante de las firmas conjuntas, abajo en la ventana: quién ha firmado, que ya han firmado todos, que se está abriendo una o por qué no se ha podido.

import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import "./RoundToast.css";

interface RoundToastProps {
  children: ReactNode;
  /** Si cuenta un fallo. */
  failed?: boolean;
  action?: { label: string; run: () => void } | null;
  onDismiss?: () => void;
}

export function RoundToast({
  children,
  failed = false,
  action = null,
  onDismiss,
}: RoundToastProps) {
  const { t } = useTranslation();
  return (
    <div className="round-toast" role={failed ? "alert" : "status"}>
      <span className="rf-body round-toast__text">{children}</span>
      {action && (
        <Button variant="secondary" onClick={action.run}>
          {action.label}
        </Button>
      )}
      {onDismiss && (
        <Button variant="ghost" size="sm" aria-label={t("actions.dismiss")} onClick={onDismiss}>
          <Icon name="close" />
        </Button>
      )}
    </div>
  );
}
