//! Las filas de las firmas conjuntas en marcha, que comparten el menú «Abrir» y el centro de la ventana sin nada abierto.

import { useTranslation } from "react-i18next";
import { Icon } from "../design-system/icons";
import { MenuItem } from "../design-system/Menu";
import "../documents/DocumentTabs.css";
import "./RoundRows.css";
import { isStillSharedByYou, type RememberedRound } from "./round";
import { roundStatus } from "./roundStatus";

export interface RoundRowsProps {
  rounds: readonly RememberedRound[];
  /** Mientras no se puede poner otro documento delante, no se abre ninguna. */
  locked?: boolean;
  onSelect: (id: string) => void;
  /** No la ofrecen las que la persona sigue compartiendo. */
  onRemove: (id: string) => void;
}

function RoundRows({
  rounds,
  locked = false,
  onSelect,
  onRemove,
  inMenu = false,
}: RoundRowsProps & { inMenu?: boolean }) {
  const { t } = useTranslation();
  const Row = inMenu ? MenuItem : "button";
  return rounds.map((round) => {
    const { id, documentName: name, status, news } = round;
    return (
      <div key={id} role="presentation" className="round-item">
        <Row
          type="button"
          className="recent-row round-row"
          disabled={locked || status === "noLongerShared"}
          onClick={() => onSelect(id)}
        >
          <span className="recent-row__text">
            <span className="recent-row__title">
              <span className="recent-row__name">{name}</span>
            </span>
            <span
              className={
                status === "awaitsYou"
                  ? "recent-row__folder round-row__yours"
                  : "recent-row__folder"
              }
            >
              {roundStatus(round, t)}
            </span>
          </span>
          {news && <span className="round-row__news" role="img" aria-label={t("rounds.news")} />}
        </Row>
        {!isStillSharedByYou(round) && (
          <Row
            type="button"
            className="round-remove"
            aria-label={t("rounds.removeNamed", { name })}
            title={t("rounds.removeFromList")}
            onClick={() => onRemove(id)}
          >
            <Icon name="close" />
          </Row>
        )}
      </div>
    );
  });
}

/** El apartado del menú «Abrir», con su separador; sin ninguna, nada. */
export function RoundsInMenu(props: RoundRowsProps) {
  const { t } = useTranslation();
  if (props.rounds.length === 0) return null;
  return (
    <>
      <hr className="rf-divider" />
      <span className="rf-label open-menu__heading">{t("rounds.heading")}</span>
      <RoundRows {...props} inMenu />
    </>
  );
}

/** El apartado del centro de la ventana; sin ninguna, nada. */
export function RoundsSection(props: RoundRowsProps) {
  const { t } = useTranslation();
  if (props.rounds.length === 0) return null;
  return (
    <section className="recents-section rounds-section" aria-label={t("rounds.heading")}>
      <div className="recents-heading">
        <span className="rf-label recents-heading__label">{t("rounds.heading")}</span>
      </div>
      <RoundRows {...props} />
    </section>
  );
}
