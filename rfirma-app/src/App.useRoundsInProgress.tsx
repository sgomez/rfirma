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
import type { SomeoneSigned } from "./rounds/round";
import type { RoundList } from "./rounds/useRoundList";

interface RoundsInProgressInput {
  roundList: RoundList;
  documents: Pick<Documents, "tabs" | "activate" | "close">;
  shared: Pick<SharedRounds, "show" | "update" | "isGone" | "forget">;
  /** La que la persona está viendo, o `null`. */
  inFrontId: string | null;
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

export function useRoundsInProgress(input: RoundsInProgressInput): RoundsInProgress {
  const {
    roundList: { rounds, backend },
    inFrontId,
    locked,
  } = input;
  const { t } = useTranslation();
  const [signed, setSigned] = useState<readonly SomeoneSigned[]>([]);
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [trouble, setTrouble] = useState<Trouble | null>(null);
  const [changes, setChanges] = useState(0);
  const attempts = useRef(0);
  const latest = useRef(input);
  latest.current = input;

  useEffect(
    () =>
      backend.onChanged((_, news) => {
        const elsewhere = news.filter(({ id }) => id !== latest.current.inFrontId);
        setSigned((was) => [...was, ...elsewhere]);
        setChanges((times) => times + 1);
      }),
    [backend],
  );

  useEffect(() => {
    if (inFrontId === null) return;
    setSigned((was) => was.filter(({ id }) => id !== inFrontId));
  }, [inFrontId]);

  const hasNews = rounds.some(({ id, news }) => news && id === inFrontId);
  // Sin conexión la novedad sigue ahí: solo se vuelve a leer con la siguiente.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `changes` es quien la trae.
  useEffect(() => {
    if (!hasNews || inFrontId === null) return;
    backend.openAgain(inFrontId).then(
      (round) => latest.current.shared.update(round),
      (thrown: unknown) => {
        if (isGone(classify(thrown))) latest.current.shared.isGone(inFrontId);
      },
    );
  }, [hasNews, inFrontId, changes, backend]);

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
    const news = signed[0];
    if (news === undefined) return null;
    return (
      <RoundToast
        action={locked ? null : { label: t("actions.view"), run: () => void select(news.id) }}
        onDismiss={() => setSigned((was) => was.slice(1))}
      >
        {t("rounds.someoneSigned", { name: news.name, document: news.documentName })}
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

function isGone({ situation }: NamedFailure): boolean {
  return situation === "roundLinkGone";
}

function canBeRetried(failure: NamedFailure): boolean {
  return !isGone(failure) && failure.situation !== "roundLinkLost";
}
