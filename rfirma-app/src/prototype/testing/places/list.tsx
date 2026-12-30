//! PROTOTIPO desechable: la lista de firmas conjuntas con su estado, y los iconos que la abren.

import type { ReactNode } from "react";
import { MenuItem } from "../../../design-system/Menu";
import { type KnownRound, statusOf } from "../ronda/model";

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
  active = null,
  inMenu = false,
}: JointListProps & {
  /** El que está delante. */
  active?: string | null;
  inMenu?: boolean;
}) {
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
        aria-current={active === id || undefined}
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

export const Dot = () => <span className="places-dot" role="img" aria-label="Hay novedades" />;

const Glyph = ({ children }: { children: ReactNode }) => (
  <svg
    viewBox="0 0 24 24"
    width="22"
    height="22"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.7"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    {children}
  </svg>
);

export const SignGlyph = () => (
  <Glyph>
    <path d="M4 20h16M6 16l1-4 9-9 3 3-9 9z" />
  </Glyph>
);
export const BatchGlyph = () => (
  <Glyph>
    <path d="M8 3h8l4 4v10H8zM16 17v4H4V8h4" />
  </Glyph>
);
export const JointGlyph = () => (
  <Glyph>
    <circle cx="9" cy="8" r="3.500" />
    <path d="M3 20c0-4 2.500-6 6-6s6 2 6 6M15.500 4.800a3.500 3.500 0 0 1 0 6.400M17.500 14.500c2.300.7 3.500 2.600 3.500 5.500" />
  </Glyph>
);
export const GearGlyph = () => (
  <Glyph>
    <circle cx="12" cy="12" r="3" />
    <path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.200 2.200M16.200 16.200l2.200 2.200M5.600 18.400l2.200-2.200M16.200 7.800l2.200-2.200" />
    <circle cx="12" cy="12" r="6.500" />
  </Glyph>
);
