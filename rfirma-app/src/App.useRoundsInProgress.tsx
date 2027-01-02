//! Las firmas conjuntas en marcha en la ventana principal: abrir y quitar las de la lista, poner al día la que hay delante y avisar de lo que pasa en las demás.

import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SharedRounds } from "./App.useSharedRounds";
import { Icon } from "./design-system/icons";
import type { Documents } from "./documents/useDocuments";
import { classify, type NamedFailure } from "./errors/classify";
import { errorText } from "./errors/errorMessage";
import type { RoundRowsProps } from "./rounds/RoundRows";
import { RoundToast } from "./rounds/RoundToast";
import type { CompletedRound, SomeoneSigned } from "./rounds/round";
import type { RoundList } from "./rounds/useRoundList";

interface RoundsInProgressInput {
  roundList: RoundList;
  documents: Pick<Documents, "tabs" | "activate" | "close">;
  shared: Pick<SharedRounds, "show" | "forget" | "inHand" | "inFrontId">;
  /** Hay una firma o un enlace a medias, y no se puede poner otro documento delante. */
  locked: boolean;
  /** Deja a la vista los documentos, si los tapaba otra cosa. */
  onUncover: () => void;
}

interface RoundsInProgress {
  list: RoundRowsProps;
  toast: ReactNode;
}

interface Trouble {
  failure: NamedFailure;
  retry: () => void;
}

type Notice = ({ kind: "signed" } & SomeoneSigned) | ({ kind: "completed" } & CompletedRound);

export function useRoundsInProgress(input: RoundsInProgressInput): RoundsInProgress {
  const {
    roundList: { rounds, unattended, catchUp, backend },
    shared: { inFrontId },
    locked,
  } = input;
  const { t } = useTranslation();
  const [notices, setNotices] = useState<readonly Notice[]>([]);
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [trouble, setTrouble] = useState<Trouble | null>(null);
  const attempts = useRef(0);
  const latest = useRef(input);
  latest.current = input;

  useEffect(
    () =>
      backend.onChanged((_, signed, completed) => {
        const arrived: Notice[] = [
          ...signed.map((one) => ({ kind: "signed" as const, ...one })),
          ...completed.map((one) => ({ kind: "completed" as const, ...one })),
        ];
        const elsewhere = arrived.filter(({ id }) => id !== latest.current.shared.inFrontId);
        const isCompleted = (id: string) => completed.some((one) => one.id === id);
        setNotices((was) => [...was.filter(({ id }) => !isCompleted(id)), ...elsewhere]);
      }),
    [backend],
  );

  useEffect(() => {
    if (inFrontId === null) return;
    setNotices((was) => was.filter(({ id }) => id !== inFrontId));
  }, [inFrontId]);

  useEffect(() => {
    const shared = rounds.filter(({ status }) => status !== "noLongerShared");
    setNotices((was) => was.filter(({ id }) => shared.some((one) => one.id === id)));
  }, [rounds]);

  const pending = inFrontId === null ? undefined : unattended[inFrontId];
  useEffect(() => {
    if (inFrontId === null || pending === undefined) return;
    void catchUp(inFrontId, latest.current.shared.inHand.openAgain).catch(() => {});
  }, [inFrontId, pending, catchUp]);

  // Aquí y no en `useRoundList`: lo que encuentre se pierde si sale antes de las suscripciones de arriba.
  useEffect(() => void backend.check().catch(() => {}), [backend]);

  const select = async (id: string) => {
    const { documents, shared, onUncover } = latest.current;
    if (latest.current.locked) return;
    onUncover();
    setTrouble(null);
    attempts.current += 1;
    const mine = attempts.current;
    if (documents.tabs.some((tab) => tab.id === id)) {
      setOpeningId(null);
      documents.activate(id);
      return;
    }
    setOpeningId(id);
    try {
      const round = await backend.openAgain(id);
      if (mine === attempts.current) await shared.show(round);
    } catch (thrown) {
      if (mine === attempts.current)
        setTrouble({ failure: classify(thrown), retry: () => void select(id) });
    } finally {
      if (mine === attempts.current) setOpeningId(null);
    }
  };

  const remove = async (id: string) => {
    setTrouble(null);
    if (openingId === id) {
      attempts.current += 1;
      setOpeningId(null);
    }
    try {
      await backend.forget(id);
      latest.current.documents.close(id);
      latest.current.shared.forget(id);
    } catch (thrown) {
      setTrouble({ failure: classify(thrown), retry: () => void remove(id) });
    }
  };

  const toastNow = () => {
    if (trouble !== null) {
      const { title, body } = errorText(trouble.failure.situation, t);
      return (
        <RoundToast
          failed
          action={
            !locked && canBeRetried(trouble.failure)
              ? { label: t("actions.retry"), run: trouble.retry }
              : null
          }
          onDismiss={() => setTrouble(null)}
        >
          {body === undefined ? `${title}.` : `${title}. ${body}`}
        </RoundToast>
      );
    }
    if (openingId !== null)
      return (
        <RoundToast>
          <Icon name="loading" />
          {t("rounds.opening")}
        </RoundToast>
      );
    const news = notices[0];
    if (news === undefined) return null;
    return (
      <RoundToast
        action={locked ? null : { label: t("actions.view"), run: () => void select(news.id) }}
        onDismiss={() => setNotices((was) => was.slice(1))}
      >
        {news.kind === "signed"
          ? t("rounds.someoneSigned", { name: news.name, document: news.documentName })
          : t("rounds.everyoneSigned", { document: news.documentName })}
      </RoundToast>
    );
  };

  return {
    list: {
      rounds,
      locked,
      onSelect: (id) => void select(id),
      onRemove: (id) => void remove(id),
    },
    toast: toastNow(),
  };
}

function canBeRetried({ situation }: NamedFailure): boolean {
  return !["roundLinkGone", "roundLinkLost", "roundNeedsNewerApp"].includes(situation);
}
