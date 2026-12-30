//! PROTOTIPO desechable: el diálogo «Abrir enlace», que abre el documento en cuanto reconoce lo pegado.

import { useEffect, useId, useRef, useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../../../design-system/Button";
import { Dialog } from "../../../design-system/Dialog";
import { Icon } from "../../../design-system/icons";
import { type Read, readLink, useWait } from "./model";
import { Trouble } from "./pieces";

export type PasteState = Read | "typing" | "opening" | "offline" | "gone";

/** Con esto la barra del prototipo pega sin portapapeles. */
const PASTE = "ronda:paste";
export const pasteText = (text: string) =>
  window.dispatchEvent(new CustomEvent(PASTE, { detail: text }));

const TROUBLES: Partial<Record<PasteState, string>> = {
  none: "Ahí no hay ningún enlace.",
  incomplete: "El enlace está cortado. Copia el mensaje entero.",
  offline: "Sin conexión.",
  gone: "Este enlace ya no funciona.",
};

export interface LinkProps {
  text?: string;
  state?: PasteState;
}

export function OpenLinkDialog({
  text: initialText = "",
  state: initialState = "typing",
  onOpened = fn(),
  onClose = fn(),
}: LinkProps & { onOpened?: () => void; onClose?: () => void }) {
  const [text, setText] = useState(initialText);
  const [state, setState] = useState<PasteState>(initialState);
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  useWait(state === "opening" ? 2 : null, onOpened);
  const take = (next: string) => {
    setText(next);
    const read = readLink(next);
    setState(next.trim() === "" ? "typing" : read === "ok" ? "opening" : read);
  };
  const latest = useRef(take);
  latest.current = take;
  useEffect(() => {
    field.current?.focus();
    const onPaste = (event: Event) => latest.current((event as CustomEvent<string>).detail);
    window.addEventListener(PASTE, onPaste);
    return () => window.removeEventListener(PASTE, onPaste);
  }, []);
  const trouble = TROUBLES[state];
  return (
    <Dialog label="Abrir enlace" className="ronda-dialog" onClose={onClose}>
      <label className="rf-title" htmlFor={id}>
        Pega el mensaje que has recibido
      </label>
      {state === "opening" ? (
        <div className="rf-input ronda-paste ronda-paste--opening" role="status">
          <Icon name="loading" /> Abriendo…
        </div>
      ) : (
        <textarea
          id={id}
          ref={field}
          className="rf-input ronda-paste"
          value={text}
          onFocus={(event) => event.currentTarget.select()}
          onChange={(event) => take(event.target.value)}
        />
      )}
      {trouble && <Trouble>{trouble}</Trouble>}
      <div className="ronda-actions">
        <Button variant="ghost" onClick={onClose}>
          Cancelar
        </Button>
        {state === "offline" && (
          <Button variant="primary" onClick={() => setState("opening")}>
            Reintentar
          </Button>
        )}
      </div>
    </Dialog>
  );
}
