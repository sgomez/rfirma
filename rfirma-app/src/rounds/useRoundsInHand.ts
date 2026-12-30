//! Los documentos compartidos abiertos en la ventana y lo que se hace con ellos: decir quién se es, firmar, dejar de esperar, comprobar la firma y esperar a que otra persona termine.

import { useCallback, useEffect, useRef, useState } from "react";
import { classify } from "../errors/classify";
import type { SigningOrder } from "../signing/flow";
import {
  isNoLongerShared,
  type RememberedRound,
  type RoundSigningResult,
  type RoundsBackend,
  type SharedRound,
} from "./round";
import {
  choosing,
  failedAs,
  guessedIn,
  identifiedAs,
  lookedAtAgain,
  meIn,
  openedAs,
  type RoundInHand,
  rivalIn,
  settledAs,
  signedCount,
  signingFrom,
} from "./roundInHand";

/** Cada cuánto se mira si ha terminado quien está firmando. */
export const LOOK_AGAIN_MS = 15_000;

type RoundsById = Readonly<Record<string, RoundInHand>>;

export interface RoundsInHand {
  byId: RoundsById;
  /** El que se está firmando; de uno en uno. */
  signing: { id: string; round: RoundInHand } | null;
  opened: (round: SharedRound) => void;
  /** Pone al día uno abierto que alguien ha vuelto a leer. */
  update: (round: SharedRound) => void;
  /** Han dejado de compartir uno que está abierto. */
  isGone: (id: string) => void;
  /** Lo vuelve a leer y lo pone al día; falla si no se puede leer, salvo que hayan dejado de compartirlo. */
  lookAgain: (id: string) => Promise<void>;
  /** Olvida cómo iba, también si no se sabía si la firma había llegado. */
  forget: (id: string) => void;
  choose: (id: string, signer: number) => void;
  sign: (order: SigningOrder) => Promise<void>;
  stopWaiting: (id: string) => void;
  check: (id: string) => Promise<void>;
  dismiss: (id: string) => void;
  identify: (id: string, certificate: string | null) => Promise<void>;
}

/** `onNewVersion` avisa de que el documento lleva una firma más; solo se espera por los de `openIds`. */
export function useRoundsInHand(
  rounds: RoundsBackend,
  openIds: readonly string[],
  onNewVersion: (id: string) => void,
): RoundsInHand {
  const [byId, setById] = useState<RoundsById>({});
  const now = useRef(byId);
  const lastCertificate = useRef<string | null>(null);
  const tellNewVersion = useRef(onNewVersion);
  tellNewVersion.current = onNewVersion;

  const change = useCallback((id: string, step: (was: RoundInHand) => RoundInHand) => {
    const was = now.current[id];
    if (was === undefined) return;
    const next = step(was);
    now.current = { ...now.current, [id]: next };
    setById(now.current);
    if (signedCount(next.round) !== signedCount(was.round)) tellNewVersion.current(id);
  }, []);

  useEffect(
    () => rounds.onChanged((remembered) => closeAsIn(remembered, change)),
    [rounds, change],
  );

  const lookAt = useCallback(
    async (id: string, isWanted: () => boolean = () => true) => {
      try {
        const round = await rounds.lookAgain(id);
        if (isWanted()) change(id, (was) => lookedAtAgain(was, round));
      } catch (thrown) {
        if (!isNoLongerShared(thrown)) throw thrown;
        if (isWanted()) change(id, (was) => ({ ...was, life: "noLongerShared" }));
      }
    },
    [rounds, change],
  );

  const waiting = openIds
    .filter((id) => {
      const inHand = byId[id];
      return inHand !== undefined && rivalIn(inHand) !== null;
    })
    .join(" ");
  useEffect(() => {
    if (waiting === "") return;
    let timer: ReturnType<typeof setTimeout>;
    let current = true;
    const look = (id: string) => lookAt(id, () => current).catch(() => {});
    const later = () => {
      timer = setTimeout(async () => {
        await Promise.all(waiting.split(" ").map(look));
        if (current) later();
      }, LOOK_AGAIN_MS);
    };
    later();
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [waiting, lookAt]);

  // Para no ofrecer a quien ha firmado mientras tanto.
  const readAgain = async (id: string) => {
    const round = await rounds.lookAgain(id).catch(() => null);
    if (round !== null) change(id, (was) => lookedAtAgain(was, round));
  };

  const settling = async (id: string, checked: boolean, action: Promise<RoundSigningResult>) => {
    try {
      const result = await action;
      change(id, (was) => settledAs(was, result, checked));
    } catch (thrown) {
      const failure = classify(thrown);
      change(id, (was) => failedAs(was, failure, checked));
      if (failure.situation === "roundWhoIsSigning") await readAgain(id);
    }
  };

  const signingId = Object.keys(byId).find((id) => byId[id]?.step != null);
  const signing = signingId === undefined ? undefined : byId[signingId];

  return {
    byId,
    signing:
      signingId === undefined || signing === undefined ? null : { id: signingId, round: signing },
    opened: (round) => {
      now.current = { ...now.current, [round.id]: openedAs(round, now.current[round.id]) };
      setById(now.current);
    },
    update: (round) => change(round.id, (was) => lookedAtAgain(was, round)),
    isGone: (id) => change(id, (was) => ({ ...was, life: "noLongerShared" })),
    lookAgain: (id) => lookAt(id),
    forget: (id) => {
      const { [id]: _, ...rest } = now.current;
      now.current = rest;
      setById(rest);
    },
    choose: (id, signer) => change(id, (was) => choosing(was, signer)),
    sign: async (order) => {
      const id = order.document;
      const was = now.current[id];
      const me = was === undefined ? null : meIn(was);
      if (me === null || Object.values(now.current).some(({ step }) => step !== null)) return;
      change(id, (before) => signingFrom(before, "waitingForTurn"));
      const onStep = (step: RoundInHand["step"]) =>
        change(id, (before) => (before.step === null ? before : { ...before, step }));
      await settling(id, false, rounds.sign(order, me, onStep));
    },
    stopWaiting: (id) => {
      change(id, (was) => ({ ...was, cancelling: true }));
      void rounds.cancelSigning(id).catch(() => {});
    },
    check: async (id) => {
      change(id, (was) => signingFrom(was, "sending"));
      await settling(id, true, rounds.checkSignature(id));
    },
    dismiss: (id) => change(id, (was) => ({ ...was, notice: null })),
    identify: useCallback(
      async (id, certificate) => {
        const asked = now.current[id];
        if (asked === undefined) return;
        const { chosen, round } = asked;
        lastCertificate.current = certificate;
        const { signer, signed } = await rounds
          .participant(id, certificate, chosen)
          .catch(() => ({ signer: guessedIn(round, chosen), signed: false }));
        if (lastCertificate.current !== certificate) return;
        change(id, (was) =>
          was.chosen === chosen && was.round === round && was.step === null
            ? identifiedAs(was, { certificate, chosen, round, signer, signed })
            : was,
        );
      },
      [rounds, change],
    ),
  };
}

/** Las que mientras tanto han caducado o se han dejado de compartir. */
function closeAsIn(
  remembered: readonly RememberedRound[],
  change: (id: string, step: (was: RoundInHand) => RoundInHand) => void,
) {
  for (const { id, status } of remembered)
    if (status === "expired" || status === "noLongerShared")
      change(id, (was) => ({ ...was, life: status }));
}
