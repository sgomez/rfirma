//! El velo que dice qué pasará al soltar lo que se arrastra encima de la ventana; no es la zona de soltar.

import { useTranslation } from "react-i18next";
import type { Dragging } from "./drops";
import "./DragVeil.css";

export function DragVeil({ dragging }: { dragging: Dragging }) {
  const { t } = useTranslation();
  return (
    <div className="rf-scrim drag-veil" role="status">
      <span className="rf-title drag-veil__text">
        {dragging === "several" ? t("drag.several") : t("drag.one")}
      </span>
    </div>
  );
}
