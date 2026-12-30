//! PROTOTIPO desechable: el mismo documento visto desde el equipo de cada persona, para recorrer la firma conjunta de principio a fin.

import { useEffect, useState } from "react";
import { Desk } from "./desk";
import { MARTA, type Round, setShortWaits } from "./model";
import { UNSIGNED } from "./own";

export function Computers() {
  const [round, setRound] = useState<Round | null>(null);
  const [current, setCurrent] = useState(MARTA.id);
  const [opened, setOpened] = useState<readonly string[]>([]);
  const [short, setShort] = useState(true);
  useEffect(() => {
    setShortWaits(short);
    return () => setShortWaits(false);
  }, [short]);

  const people = round?.signers ?? [MARTA];
  const owner = people.find(({ id }) => id === current) ?? MARTA;
  const organizes = owner.id === MARTA.id;
  const knows = round !== null && (organizes || opened.includes(owner.id));

  return (
    <div>
      <div className="ronda-bar" role="toolbar" aria-label="Equipos">
        {people.map(({ id, name }) => (
          <button
            key={id}
            type="button"
            aria-pressed={id === owner.id}
            onClick={() => setCurrent(id)}
          >
            Equipo de {name}
          </button>
        ))}
        <label>
          <input
            type="checkbox"
            checked={short}
            onChange={(event) => setShort(event.target.checked)}
          />
          Esperas cortas
        </label>
      </div>
      <Desk
        key={owner.id}
        owner={owner}
        own={organizes && round === null ? UNSIGNED : null}
        docs={knows ? [{ round, me: owner.id, organizes }] : []}
        arriving={round ? { round, me: null, organizes: false } : undefined}
        onRound={(next) => {
          setRound(next);
          setOpened((was) => [...was, owner.id]);
        }}
      />
    </div>
  );
}
