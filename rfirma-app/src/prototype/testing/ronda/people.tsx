//! PROTOTIPO desechable: la columna izquierda de un documento compartido, con quién ha firmado, el avance y, solo para quien lo comparte, el mensaje y dejar de compartirlo.

import { useCallback, useId, useRef, useState } from "react";
import { Button } from "../../../design-system/Button";
import { Icon } from "../../../design-system/icons";
import { Menu, MenuItem } from "../../../design-system/Menu";
import { ProgressBar } from "../../../design-system/ProgressBar";
import "../../../signing/MassSigningCenter.css";
import { isComplete, type Round, type Signer, signedCount } from "./model";
import { muted, StateMark, stateText } from "./pieces";

export type Stage = "turn" | "signing" | "publishing";

const STAGE: Record<Stage, { text: string; usual: number; hint: string; done: number }> = {
  turn: { text: "Esperando turno…", usual: 20, hint: "Unos 15 segundos", done: 0 },
  signing: { text: "Firmando…", usual: 3, hint: "", done: 1 },
  publishing: { text: "Enviando la firma…", usual: 15, hint: "Unos 10 segundos", done: 2 },
};

export function PeopleColumn({
  round,
  me,
  creator,
  stage,
  elapsed,
  rival,
  copied,
  onCopy,
  onCancelTurn,
  onChoose,
  onNotMe,
  onStopSharing,
  onBack,
}: {
  round: Round;
  me: Signer | null;
  creator: boolean;
  stage: Stage | null;
  elapsed: number;
  /** Quien está firmando y hace esperar. */
  rival: string | null;
  copied: boolean;
  onCopy: () => void;
  onCancelTurn: () => void;
  /** Decir quién eres; sin ello, no se pregunta. */
  onChoose?: (id: string) => void;
  /** Con ello, tu fila deja decir que no eres tú. */
  onNotMe?: () => void;
  onStopSharing: () => void;
  /** Vuelve al listado de firmas conjuntas. */
  onBack?: () => void;
}) {
  const complete = isComplete(round);
  const open = round.life === "open" && !complete;
  return (
    <section className="mass-signing__list" aria-label="Quién firma">
      {onBack && (
        <Button variant="ghost" className="ronda-back" onClick={onBack}>
          <Icon name="previousPage" /> Firmas conjuntas
        </Button>
      )}
      <div className="ronda-head">
        <span className="ronda-head__text">
          <span className="rf-title">
            {complete
              ? "Firmado por todos"
              : `${signedCount(round)} de ${round.signers.length} firmas`}
          </span>
          {!complete && (
            <span className={`rf-caption ${muted}`}>
              {open ? `Hasta el ${round.expires}` : `Caducó el ${round.expires}`}
            </span>
          )}
        </span>
        {creator && stage === null && <CreatorMenu onStopSharing={onStopSharing} />}
      </div>
      {stage && <Progress stage={stage} elapsed={elapsed} onCancel={onCancelTurn} />}
      {rival && (
        <div className="ronda-progress" role="status">
          <span className="rf-body">{rival} está firmando</span>
          <span className={`rf-caption ${muted}`}>Te avisamos en cuanto termine.</span>
        </div>
      )}
      <div className="mass-signing__rows ronda-people">
        {onChoose && <span className="rf-label ronda-ask">¿Quién eres?</span>}
        <ul aria-label="Firmantes">
          {round.signers.map((signer) => (
            <li key={signer.id}>
              <Person
                signer={signer}
                you={signer.id === me?.id}
                onChoose={onChoose && signer.state.kind === "missing" ? onChoose : undefined}
                onNotMe={signer.id === me?.id ? onNotMe : undefined}
              />
            </li>
          ))}
        </ul>
      </div>
      {creator && open && (
        <div className="ronda-foot">
          <Button
            variant={signedCount(round) <= 1 && !copied ? "primary" : "secondary"}
            onClick={onCopy}
          >
            <Icon name={copied ? "done" : "copy"} />
            {copied ? "Copiado" : "Copiar mensaje con el enlace"}
          </Button>
          <Button variant="secondary">Enviar por correo</Button>
        </div>
      )}
    </section>
  );
}

function Person({
  signer,
  you,
  onChoose,
  onNotMe,
}: {
  signer: Signer;
  you: boolean;
  onChoose?: (id: string) => void;
  onNotMe?: () => void;
}) {
  const content = (
    <>
      <span className="ronda-person__mark" aria-hidden="true">
        <StateMark state={signer.state} />
      </span>
      <span className="ronda-person__text">
        <span className="rf-body ronda-person__name">
          {signer.name}
          {you && " (tú)"}
        </span>
        <span className={`rf-caption ${muted}`}>{stateText(signer.state)}</span>
      </span>
    </>
  );
  if (onChoose)
    return (
      <button
        type="button"
        className="ronda-person ronda-person--choice"
        onClick={() => onChoose(signer.id)}
      >
        {content}
      </button>
    );
  return (
    <div className={you ? "ronda-person ronda-person--you" : "ronda-person"}>
      {content}
      {onNotMe && (
        <Button variant="ghost" onClick={onNotMe}>
          No soy yo
        </Button>
      )}
    </div>
  );
}

function Progress({
  stage,
  elapsed,
  onCancel,
}: {
  stage: Stage;
  elapsed: number;
  onCancel: () => void;
}) {
  const { text, usual, hint, done } = STAGE[stage];
  return (
    <div className="ronda-progress">
      <div className="ronda-progress__line">
        <span className="rf-body" role="status">
          {text}
        </span>
        <span className={`rf-caption ${muted}`}>
          {elapsed > usual ? "Tarda más de lo normal" : hint}
        </span>
      </div>
      <ProgressBar value={done + Math.min(elapsed / usual, 0.95)} max={3} aria-label={text} />
      {stage === "turn" && (
        <div className="ronda-actions">
          <Button variant="secondary" onClick={onCancel}>
            Cancelar
          </Button>
        </div>
      )}
    </div>
  );
}

/** Lo que solo puede hacer quien comparte, y pocas veces. */
function CreatorMenu({ onStopSharing }: { onStopSharing: () => void }) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const close = useCallback(() => setOpen(false), []);
  return (
    <div className="ronda-menu" ref={anchor}>
      <Button
        variant="ghost"
        size="sm"
        ref={trigger}
        aria-label="Más acciones"
        title="Más acciones"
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
        anchorRef={anchor}
        returnFocusRef={trigger}
        id={menuId}
        className="open-menu open-menu--right"
      >
        <MenuItem
          onClick={() => {
            close();
            onStopSharing();
          }}
        >
          Dejar de compartir…
        </MenuItem>
      </Menu>
    </div>
  );
}
