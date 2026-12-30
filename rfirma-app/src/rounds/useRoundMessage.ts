//! El mensaje de cada documento que organiza la persona, para copiarlo o mandarlo cuantas veces haga falta.

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { CreatedRound, RoundsBackend, SharedRound } from "./round";
import { roundMessage } from "./roundMessage";

interface Sent {
  copied: boolean;
  mailNotOpened: boolean;
}

const UNSENT: Sent = { copied: false, mailNotOpened: false };

/** `round` es el que hay delante si lo organiza la persona, o `null`. */
export function useRoundMessage(rounds: RoundsBackend, round: SharedRound | null) {
  const { t, i18n } = useTranslation();
  const [links, setLinks] = useState<Readonly<Record<string, CreatedRound>>>({});
  const [sent, setSent] = useState<Readonly<Record<string, Sent>>>({});
  const id = round?.id ?? null;
  const link = id === null ? undefined : links[id];

  const know = (known: string, created: CreatedRound) =>
    setLinks((was) => ({ ...was, [known]: created }));
  const note = (noted: string, change: Partial<Sent>) =>
    setSent((was) => ({ ...was, [noted]: { ...(was[noted] ?? UNSENT), ...change } }));

  // El enlace se pide antes de pulsar: copiar después de esperar pierde el gesto de la persona.
  // biome-ignore lint/correctness/useExhaustiveDependencies: solo al cambiar de documento.
  useEffect(() => {
    if (id === null || link !== undefined) return;
    void rounds.shareAgain(id).then(
      (created) => know(id, created),
      () => {},
    );
  }, [id, rounds]);

  const message =
    round === null || link === undefined
      ? null
      : roundMessage(t, round.documentName, link, i18n.language);

  return {
    message,
    ...((id === null ? undefined : sent[id]) ?? UNSENT),
    know,
    copy: async () => {
      if (id === null || message === null) return;
      await navigator.clipboard.writeText(message.body).then(
        () => note(id, { copied: true }),
        () => note(id, { copied: false }),
      );
    },
    mail: async () => {
      if (id === null || message === null) return;
      await rounds.openMail(message.subject, message.body).then(
        () => note(id, { mailNotOpened: false }),
        () => note(id, { mailNotOpened: true }),
      );
    },
  };
}
