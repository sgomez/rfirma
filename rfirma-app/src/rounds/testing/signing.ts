//! Las personas, el arranque y los pasos de firmar un documento compartido que comparten las pruebas de `App`.

import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { expect, vi } from "vitest";
import { inMemoryWindowClosing } from "../../shell/windowClosing";
import type { Certificate } from "../../signing/certificate";
import type { SigningOrder } from "../../signing/flow";
import { previousSignatureOf, reportOf } from "../../signing/testing/harness";
import { DEFAULT_VISIBLE_SIGNATURE } from "../../signing/visibleSignature";
import { aCertificate, pdfsOf, renderApp } from "../../testing/harness";
import {
  inMemoryRounds,
  type RoundParticipant,
  type RoundSigner,
  type RoundSigningResult,
  type RoundSigningStep,
  type RoundsBackend,
  type SharedRound,
} from "../round";
import { CONTRACT, column, openShared } from "./harness";

export const [MARTA, ANA_RUIZ, ANA_FERRER, LUIS] = [0, 1, 2, 3];
const TODAY = new Date();
TODAY.setHours(10, 32, 0, 0);

export const people = (
  states: Partial<Record<number, RoundSigner["state"]>>,
): SharedRound["signers"] =>
  CONTRACT.signers.map((each, position) => ({ ...each, state: states[position] ?? "pending" }));

/** Han firmado quien organiza y Luis, y nadie está firmando. */
export const ROUND: SharedRound = {
  ...CONTRACT,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed" }),
};
export const BUSY: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signing" }),
};
export const FERRER_SIGNED: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed", [ANA_FERRER]: "signed" }),
};
export const RUIZ_SIGNED: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed", [ANA_RUIZ]: "signed" }).map(
    (each, position) => (position === ANA_RUIZ ? { ...each, signature: 0 } : each),
  ),
  signatures: reportOf([
    previousSignatureOf({
      name: "RUIZ GIL ANA",
      signingDate: { kind: "declared", at: TODAY.toISOString() },
    }),
  ]),
};
export const AS_RUIZ: RoundParticipant = { signer: ANA_RUIZ, signs: true, signed: false };

export const mine: Certificate = { ...aCertificate, remembered: true };
export const other: Certificate = { ...aCertificate, id: "otro", holderName: "FERRER GIL ANA" };

type Options = Parameters<typeof renderApp>[0];

export function start(overrides: Partial<RoundsBackend> = {}, options: Options = {}) {
  const user = userEvent.setup();
  const pdfs = pdfsOf({ "Contrato.pdf": 4, "otro.pdf": 2 });
  const read = vi.spyOn(pdfs, "open");
  const windowClosing = inMemoryWindowClosing();
  const participant = vi.fn<RoundsBackend["participant"]>(
    overrides.participant ??
      (async (_id, _certificate, chosen) =>
        chosen === null ? AS_RUIZ : { signer: chosen, signs: true, signed: false }),
  );
  renderApp({
    rounds: inMemoryRounds({ open: async () => ROUND, ...overrides, participant }),
    certificates: { list: async () => [mine, other] },
    pdfs,
    windowClosing,
    initialSignature: { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true },
    ...options,
  });
  return { user, read, windowClosing, participant };
}

/** Quien contesta lo que el backend, sin nada recordado: lo elegido, si sigue pendiente, o la única que falta. */
export const likeTheBackend =
  (now: () => SharedRound): RoundsBackend["participant"] =>
  async (_id, _certificate, chosen) => {
    const left = now().signers.flatMap(({ state }, position) =>
      state === "signed" ? [] : [position],
    );
    const only = left.length === 1 ? (left[0] ?? null) : null;
    return {
      signer: chosen !== null && left.includes(chosen) ? chosen : only,
      signs: true,
      signed: false,
    };
  };

/** Quien contesta que es Ana Ruiz y, una vez firmado, que ya ha firmado. */
export const signingOnce = () =>
  vi
    .fn<RoundsBackend["participant"]>()
    .mockResolvedValueOnce(AS_RUIZ)
    .mockResolvedValue({ signer: ANA_RUIZ, signs: true, signed: true });

/** Una firma que la prueba lleva paso a paso. */
export function aSigning() {
  let step: (step: RoundSigningStep) => void = () => {};
  let finish: (result: RoundSigningResult) => void = () => {};
  let fail: (thrown: unknown) => void = () => {};
  const sign = vi.fn(
    (_order: SigningOrder, _signer: number, onStep: (step: RoundSigningStep) => void) => {
      step = onStep;
      return new Promise<RoundSigningResult>((resolve, reject) => {
        finish = resolve;
        fail = reject;
      });
    },
  );
  return {
    sign,
    step: (next: RoundSigningStep) => act(() => step(next)),
    finish: (outcome: RoundSigningResult["outcome"], round = ROUND) =>
      act(async () => finish({ outcome, round })),
    fail: (situation: string) => act(async () => fail({ situation, detail: "x" })),
  };
}

export const failure = (situation: string) => ({ situation, detail: "x" });
export const signButton = () => screen.findByRole("button", { name: "Firmar" });
export const readyToSign = async () => {
  const button = await signButton();
  await waitFor(() => expect(button).toBeEnabled());
  return button;
};
export const whoAreYou = () => screen.findByRole("combobox", { name: "¿Quién eres?" });
export const noQuestion = () => screen.queryByRole("combobox", { name: "¿Quién eres?" }) === null;
export const names = () => screen.getAllByRole("option").map((each) => each.textContent);
export const sayWho = async (user: UserEvent, name: string) => {
  await user.click(await whoAreYou());
  await user.click(screen.getByRole("option", { name }));
};
export const rowOf = async (name: string) => {
  const row = within(await column())
    .getAllByRole("listitem")
    .find((each) => each.textContent?.startsWith(name));
  if (row === undefined) throw new Error(`no hay fila de ${name}`);
  return row;
};

export async function pressSign(user: UserEvent) {
  await openShared(user);
  await user.click(await readyToSign());
}
