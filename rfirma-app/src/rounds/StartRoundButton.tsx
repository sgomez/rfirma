//! «Iniciar firma conjunta…», el botón que cierra el panel derecho cuando el documento lo admite.

import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";

export function StartRoundButton({
  disabled,
  onClick,
}: {
  disabled: boolean;
  onClick: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Button variant="secondary" disabled={disabled} onClick={onClick}>
      {t("rounds.start")}
    </Button>
  );
}
