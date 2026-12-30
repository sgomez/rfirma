//! La zona de soltar: el recuadro discontinuo que invita a arrastrar un PDF o una carpeta y ofrece abrir uno u otra, o un enlace; la misma en la bienvenida y en el visor vacío.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import "./DropZone.css";

interface DropZoneProps {
  onOpen: () => void;
  /** Sin él, la zona solo ofrece abrir un PDF. */
  onOpenFolder?: () => void;
  /** Pegar el mensaje de una firma conjunta. */
  onOpenLink?: () => void;
}

export function DropZone({ onOpen, onOpenFolder, onOpenLink }: DropZoneProps) {
  const { t } = useTranslation();
  return (
    <div className="drop-zone">
      <span className="drop-zone__icon">
        <Icon name="dropFile" size={32} />
      </span>
      <span className="rf-title drop-zone__title">{t("viewer.dropZone")}</span>
      <div className="drop-zone__buttons">
        <Button variant="ghost" onClick={onOpen}>
          {t("tabs.openPdf")}
        </Button>
        {onOpenFolder && (
          <Button variant="ghost" onClick={onOpenFolder}>
            {t("tabs.openFolder")}
          </Button>
        )}
        {onOpenLink && (
          <Button variant="ghost" onClick={onOpenLink}>
            {t("tabs.openLink")}
          </Button>
        )}
      </div>
    </div>
  );
}
