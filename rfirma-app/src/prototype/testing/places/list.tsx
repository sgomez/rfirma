//! PROTOTIPO desechable: la lista de firmas conjuntas con su estado, para el menú «Abrir» y para la ventana sin nada abierto.

import { MenuItem } from "../../../design-system/Menu";
import { type KnownRound, statusOf } from "../ronda/model";
import "./places.css";

export interface JointListProps {
  docs: readonly KnownRound[];
  /** Los que han cambiado desde la última vez que se abrieron. */
  news: ReadonlySet<string>;
  onSelect: (id: string) => void;
}

export function JointRows({
  docs,
  news,
  onSelect,
  inMenu = false,
}: JointListProps & { inMenu?: boolean }) {
  const Row = inMenu ? MenuItem : "button";
  const sorted = [...docs].sort(
    (one, two) => Number(statusOf(two).yours) - Number(statusOf(one).yours),
  );
  return sorted.map((doc) => {
    const { text, yours } = statusOf(doc);
    const { id, document } = doc.round;
    return (
      <Row
        key={id}
        type="button"
        className="recent-row places-row"
        disabled={doc.round.life === "cancelled"}
        onClick={() => onSelect(id)}
      >
        <span className="recent-row__text">
          <span className="recent-row__title">
            <span className="recent-row__name">{document}</span>
          </span>
          <span className={yours ? "recent-row__folder places-row__yours" : "recent-row__folder"}>
            {text}
          </span>
        </span>
        {news.has(id) && <Dot />}
      </Row>
    );
  });
}

const Dot = () => <span className="places-dot" role="img" aria-label="Hay novedades" />;

/** La lista en el centro de la ventana, sin nada abierto. */
export function JointSection(props: JointListProps) {
  if (props.docs.length === 0) return null;
  return (
    <section className="recents-section" aria-label="Firmas conjuntas">
      <div className="recents-heading">
        <span className="rf-label recents-heading__label">Firmas conjuntas</span>
      </div>
      <JointRows {...props} />
    </section>
  );
}
