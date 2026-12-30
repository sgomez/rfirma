//! El menú «Más acciones» de la columna de quien organiza, con «Dejar de compartir…».

import { useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { Menu, MenuItem } from "../design-system/Menu";

export function RoundOwnerMenu({ onStopSharing }: { onStopSharing: () => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const close = useCallback(() => setOpen(false), []);
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        ref={trigger}
        aria-label={t("rounds.moreActions")}
        title={t("rounds.moreActions")}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => setOpen(!open)}
      >
        <Icon name="moreActions" />
      </Button>
      <Menu
        open={open}
        onClose={close}
        anchorRef={trigger}
        returnFocusRef={trigger}
        id={menuId}
        portal={{}}
      >
        <MenuItem
          onClick={() => {
            close();
            onStopSharing();
          }}
        >
          {t("rounds.stop.item")}
        </MenuItem>
      </Menu>
    </>
  );
}
