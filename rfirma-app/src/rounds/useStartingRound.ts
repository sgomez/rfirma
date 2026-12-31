//! Iniciar una firma conjunta, por documento abierto: los nombres que se escriben, la sesión de Google, la creación del enlace y el mensaje.

import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { classify, type NamedFailure } from "../errors/classify";
import { answeredWith, type Clock, type Freshness } from "./freshness";
import type { GoogleAccount, GoogleSession } from "./googleAccount";
import { fieldsOf, type NameField, namesIn } from "./names";
import { type CreatedRound, type RoundProgress, type RoundsBackend, whyNotChecked } from "./round";
import { roundMessage } from "./roundMessage";
import type { RoundOffer } from "./useRoundOffer";

/** Por dónde va la creación del enlace. */
export type RoundStage =
  | { kind: "writing" }
  | { kind: "google" }
  | { kind: "creating"; progress: RoundProgress | null }
  | { kind: "failed"; failure: NamedFailure }
  | { kind: "created"; round: CreatedRound; freshness: Freshness };

/** Por dónde se entra en Google: con la sesión que haya, iniciándola o con otra cuenta. */
export type GoogleWay = "session" | "signIn" | "otherAccount";

/** Una firma conjunta que se inicia o que se acaba de iniciar. */
export interface StartedRound {
  source: RoundOffer;
  fields: readonly NameField[];
  stage: RoundStage;
  /** Si «Enlace creado» está delante. */
  announcing: boolean;
  copied: boolean;
  mailNotOpened: boolean;
}

const WRITING: RoundStage = { kind: "writing" };

const NO_CLIENT: NamedFailure = {
  situation: "googleClientMissing",
  detail: "NoClient",
  attemptsLeft: null,
};

/** El recién firmado no tiene asa: solo es el mismo mientras lo sea la hora de su firma. */
function isSameDocument(one: RoundOffer, other: RoundOffer | null): boolean {
  if (one.document !== null) return one.document === other?.document;
  return other?.document === null && other.signedAt?.getTime() === one.signedAt?.getTime();
}

/** Lo ya creado o creándose es del documento aunque su acuse se haya cerrado. */
function isOnItsWay({ kind }: RoundStage): boolean {
  return kind === "creating" || kind === "created";
}

/** Desde que se pide el enlace, se crea lo que se veía al pedirlo. */
function isAsFrozen(stage: RoundStage): boolean {
  return stage.kind === "google" || isOnItsWay(stage);
}

function shownNow(round: StartedRound | undefined, offer: RoundOffer | null): StartedRound | null {
  if (round === undefined) return null;
  const { source, stage } = round;
  if (offer !== null && isSameDocument(source, offer))
    return isAsFrozen(stage) ? round : { ...round, source: offer };
  return source.document !== null || isOnItsWay(stage) ? round : null;
}

interface StartingRoundInput {
  rounds: RoundsBackend;
  google: GoogleAccount;
  activeId: string | null;
  /** Los documentos abiertos: al cerrar uno se olvida lo que se inició con él. */
  openIds: readonly string[];
  offer: RoundOffer | null;
  clock: Clock;
  /** Lleva la pestaña al documento compartido; falla si no se ha podido abrir. */
  onCreated: (documentId: string, created: CreatedRound) => Promise<void>;
  /** Lo mismo, cuando la persona ya ha visto que se ha creado. */
  onOpenedLater: (documentId: string, created: CreatedRound) => Promise<void>;
}

export function useStartingRound({
  rounds,
  google,
  activeId,
  openIds,
  offer,
  clock,
  onCreated,
  onOpenedLater,
}: StartingRoundInput) {
  const { t, i18n } = useTranslation();
  const [started, setStarted] = useState<Readonly<Record<string, StartedRound>>>({});
  const turns = useRef(0);
  const offerNow = useRef(offer);
  offerNow.current = offer;
  const all = Object.values(started);
  const creating = all.some(({ stage }) => stage.kind === "creating");
  const shown = activeId === null ? null : shownNow(started[activeId], offer);

  const update = (id: string, change: Partial<StartedRound>) =>
    setStarted((was) => {
      const round = was[id];
      return round === undefined ? was : { ...was, [id]: { ...round, ...change } };
    });

  const stopWaitingForGoogle = () => {
    turns.current += 1;
    void google.cancelSignIn().catch(() => {});
  };

  const forgotten = Object.keys(started).filter((id) => !openIds.includes(id));
  const forgottenKey = forgotten.join("\n");
  // biome-ignore lint/correctness/useExhaustiveDependencies: solo cuando se cierra un documento.
  useEffect(() => {
    if (forgotten.length === 0) return;
    if (forgotten.some((id) => started[id]?.stage.kind === "google")) stopWaitingForGoogle();
    setStarted((was) =>
      Object.fromEntries(Object.entries(was).filter(([id]) => !forgotten.includes(id))),
    );
  }, [forgottenKey]);

  const signIn = async (way: GoogleWay): Promise<GoogleSession> => {
    if (way === "otherAccount") await google.signOut();
    return google.signIn();
  };

  const create = async (id: string, { source, fields }: StartedRound, way: GoogleWay) => {
    turns.current += 1;
    const turn = turns.current;
    const isCurrent = () => turn === turns.current;
    const stage = (next: RoundStage) => {
      if (isCurrent()) update(id, { stage: next });
    };
    try {
      if (way !== "session") {
        stage({ kind: "google" });
        const session = await signIn(way);
        if (!isCurrent()) return;
        if (session === "noClient") return stage({ kind: "failed", failure: NO_CLIENT });
        const gone = source.document === null && !isSameDocument(source, offerNow.current);
        if (session === "signedOut" || gone) return stage(WRITING);
      }

      stage({ kind: "creating", progress: null });
      const round = await rounds.create(
        source.document,
        namesIn(fields),
        source.organizer !== null,
        (progress) => stage({ kind: "creating", progress }),
      );
      await onCreated(id, round).catch(() => {
        const freshness = { at: clock(), asked: null };
        update(id, { stage: { kind: "created", round, freshness }, announcing: true });
      });
    } catch (thrown) {
      const failure = classify(thrown);
      if (failure.situation === "googleSessionNeeded" && way === "session" && isCurrent()) {
        await create(id, { ...blank(source), fields }, "signIn");
        return;
      }
      stage({ kind: "failed", failure });
    }
  };

  const messageOf = ({ source, stage }: StartedRound) =>
    stage.kind === "created" ? roundMessage(t, source.name, stage.round, i18n.language) : null;

  return {
    shown,
    /** Mientras se crea un enlace no se puede cerrar ni dejar su documento. */
    creating,
    start: () => {
      if (activeId === null || offer === null) return;
      const fields = started[activeId]?.fields ?? fieldsOf([]);
      setStarted((was) => ({ ...was, [activeId]: { ...blank(offer), fields } }));
    },
    leave: () => {
      if (activeId === null) return;
      setStarted(({ [activeId]: _, ...rest }) => rest);
    },
    write: (fields: readonly NameField[]) => {
      if (activeId !== null) update(activeId, { fields });
    },
    create: (way: GoogleWay) => {
      if (activeId === null || shown === null || creating) return;
      setStarted((was) =>
        Object.fromEntries(
          Object.entries(was).map(([id, round]) => [
            id,
            id !== activeId && round.stage.kind === "google" ? { ...round, stage: WRITING } : round,
          ]),
        ),
      );
      update(activeId, { source: shown.source });
      void create(activeId, shown, way);
    },
    backToNames: () => {
      if (activeId === null) return;
      if (shown?.stage.kind === "google") stopWaitingForGoogle();
      update(activeId, { stage: WRITING });
    },
    /** Vuelve a intentar abrir el que se ha creado, que trae cómo va. */
    updateCreated: async () => {
      if (activeId === null || shown?.stage.kind !== "created") return;
      const { stage } = shown;
      const now = (freshness: Freshness) => update(activeId, { stage: { ...stage, freshness } });
      now({ ...stage.freshness, asked: "updating" });
      await onOpenedLater(activeId, stage.round).catch((thrown) =>
        now(answeredWith(stage.freshness, whyNotChecked(thrown), clock())),
      );
    },
    closeAnnouncement: () => {
      if (activeId !== null) update(activeId, { announcing: false });
    },
    copyMessage: async () => {
      const message = shown && messageOf(shown);
      if (activeId === null || !message) return;
      await navigator.clipboard.writeText(message.body).then(
        () => update(activeId, { copied: true }),
        () => update(activeId, { copied: false }),
      );
    },
    mailMessage: async () => {
      const message = shown && messageOf(shown);
      if (activeId === null || !message) return;
      await rounds.openMail(message.subject, message.body).then(
        () => update(activeId, { mailNotOpened: false }),
        () => update(activeId, { mailNotOpened: true }),
      );
    },
  };
}

function blank(source: RoundOffer): StartedRound {
  return {
    source,
    fields: [],
    stage: WRITING,
    announcing: false,
    copied: false,
    mailNotOpened: false,
  };
}

export type StartingRound = ReturnType<typeof useStartingRound>;
