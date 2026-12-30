//! PROTOTIPO desechable: la columna izquierda al pedir más firmas, con quien ya ha firmado, los nombres de los demás y, al pie, crear el enlace.

import { useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../../../design-system/Button";
import { Icon } from "../../../design-system/icons";
import { ProgressBar } from "../../../design-system/ProgressBar";
import "../../../signing/MassSigningCenter.css";
import { useWait } from "./model";
import { Experimental, muted, StateMark, Trouble } from "./pieces";

const MAX_OTHERS = 9;
const CREATING_SECONDS = 15;

type Sending = "google" | "creating" | "notShareable" | "failed" | null;

export interface DraftProps {
  names?: readonly string[];
  sending?: Sending;
  /** Con la sesión de Google ya iniciada, no se vuelve a pedir. */
  signedIn?: boolean;
}

interface Field {
  key: number;
  name: string;
}

let lastKey = 0;
const fieldOf = (name: string): Field => ({ key: ++lastKey, name });
/** Siempre queda un hueco al final para el siguiente nombre. */
const withBlank = (fields: Field[]) =>
  fields.at(-1)?.name === "" ? fields : [...fields, fieldOf("")];

export function DraftColumn({
  me,
  signedAt,
  names = [],
  sending: initialSending = null,
  signedIn = false,
  onCancel = fn(),
  onCreated,
}: DraftProps & {
  me: string;
  signedAt: string;
  onCancel?: () => void;
  onCreated: (names: string[]) => void;
}) {
  const [fields, setFields] = useState(() => withBlank(names.map(fieldOf)));
  const [sending, setSending] = useState(initialSending);
  const written = fields.filter(({ name }) => name.trim() !== "");
  const tooMany = written.length > MAX_OTHERS;
  const ready = written.length > 0 && !tooMany;

  return (
    <section className="mass-signing__list" aria-label="Quién más firma">
      <div className="ronda-head">
        <span className="rf-title">¿Quién más firma?</span>
        <Experimental />
      </div>
      <fieldset
        className="mass-signing__rows ronda-people ronda-draft"
        aria-label="Firmantes"
        disabled={sending !== null}
      >
        <div className="ronda-person ronda-person--you">
          <span className="ronda-person__mark" aria-hidden="true">
            <StateMark state={{ kind: "signed", at: signedAt }} />
          </span>
          <span className="ronda-person__text">
            <span className="rf-body ronda-person__name">{me} (tú)</span>
            <span className={`rf-caption ${muted}`}>Firmado, {signedAt}</span>
          </span>
        </div>
        {fields.map((field, index) => (
          <div className="ronda-name" key={field.key}>
            <input
              className="rf-input"
              placeholder="Nombre y apellidos"
              aria-label={`Persona ${index + 1}`}
              // biome-ignore lint/a11y/noAutofocus: la columna se abre para escribir.
              autoFocus={index === 0 && names.length === 0}
              value={field.name}
              onChange={(event) =>
                setFields(
                  withBlank(
                    fields.map((each) =>
                      each === field ? { ...each, name: event.target.value } : each,
                    ),
                  ),
                )
              }
              onPaste={(event) => {
                const pasted = event.clipboardData
                  .getData("text")
                  .split(/[\n,;]+/)
                  .map((name) => name.trim())
                  .filter(Boolean);
                if (pasted.length < 2) return;
                event.preventDefault();
                setFields(
                  withBlank(
                    fields.flatMap((each) => (each === field ? pasted.map(fieldOf) : [each])),
                  ),
                );
              }}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return;
                event.preventDefault();
                event.currentTarget.parentElement?.nextElementSibling
                  ?.querySelector("input")
                  ?.focus();
              }}
            />
            {field.name !== "" && (
              <Button
                variant="ghost"
                size="sm"
                aria-label={`Quitar a ${field.name}`}
                onClick={() => setFields(withBlank(fields.filter((each) => each !== field)))}
              >
                <Icon name="close" />
              </Button>
            )}
          </div>
        ))}
        {tooMany && <Trouble>Máximo, {MAX_OTHERS + 1} personas contigo.</Trouble>}
      </fieldset>
      <div className="ronda-foot">
        <Foot
          sending={sending}
          ready={ready}
          onStart={() => setSending(signedIn ? "creating" : "google")}
          onSend={setSending}
          onCancel={onCancel}
          onDone={() => onCreated(written.map(({ name }) => name.trim()))}
        />
      </div>
    </section>
  );
}

function Foot({
  sending,
  ready,
  onStart,
  onSend,
  onCancel,
  onDone,
}: {
  sending: Sending;
  ready: boolean;
  onStart: () => void;
  onSend: (sending: Sending) => void;
  onCancel: () => void;
  onDone: () => void;
}) {
  const wait = sending === "google" ? 4 : sending === "creating" ? CREATING_SECONDS : null;
  const elapsed = useWait(wait, () => (sending === "google" ? onSend("creating") : onDone()));
  const back = (
    <Button variant="ghost" onClick={() => onSend(null)}>
      Cancelar
    </Button>
  );
  switch (sending) {
    case null:
      return (
        <>
          <span className={`rf-caption ${muted}`}>
            Se guarda cifrado en tu Google Drive. Quien tenga el enlace podrá leerlo y firmarlo.
          </span>
          <div className="ronda-actions">
            <Button variant="ghost" onClick={onCancel}>
              Cancelar
            </Button>
            <Button variant="primary" disabled={!ready} onClick={onStart}>
              Crear enlace
            </Button>
          </div>
        </>
      );
    case "google":
      return (
        <>
          <span className="rf-body" role="status">
            Entra en tu cuenta de Google en el navegador
          </span>
          <div className="ronda-actions">
            {back}
            <Button variant="secondary">Volver a abrir</Button>
          </div>
        </>
      );
    case "creating":
      return (
        <>
          <span className="rf-body" role="status">
            Creando el enlace…
          </span>
          <ProgressBar
            value={Math.min(elapsed, CREATING_SECONDS)}
            max={CREATING_SECONDS}
            aria-label="Creando el enlace"
          />
        </>
      );
    case "failed":
      return (
        <>
          <Trouble>Sin conexión. No se ha creado el enlace.</Trouble>
          <div className="ronda-actions">
            {back}
            <Button variant="primary" onClick={() => onSend("creating")}>
              Reintentar
            </Button>
          </div>
        </>
      );
    case "notShareable":
      return (
        <>
          <Trouble>La cuenta marta@example.com no deja compartir enlaces.</Trouble>
          <div className="ronda-actions">
            {back}
            <Button variant="primary" onClick={() => onSend("google")}>
              Usar otra cuenta
            </Button>
          </div>
        </>
      );
  }
}
