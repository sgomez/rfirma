//! La ventana entera con firmas conjuntas en su lista y un backend que cuenta lo que cambia en ellas, para las pruebas de `App`.

import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";
import { reportOf } from "../../signing/testing/harness";
import { document, pdfsOf, renderApp } from "../../testing/harness";
import {
  type CompletedRound,
  inMemoryRounds,
  type RememberedRound,
  type RoundsBackend,
  type SharedRound,
  type SomeoneSigned,
} from "../round";
import { aRememberedRound } from "./remembered";

export const MINUTES = aRememberedRound("Acta.pdf", { status: "awaitsYou", missing: 3 });
export const CONTRACT = aRememberedRound("Contrato.pdf", { missing: 2, yours: true });

export function sharedOf(
  { id, documentName }: RememberedRound,
  { luis = "pending" }: { luis?: SharedRound["signers"][number]["state"] } = {},
): SharedRound {
  const signer = { organizer: false, signature: null };
  return {
    id,
    documentName,
    signers: [
      { ...signer, name: "Marta Soler", organizer: true, state: "signed" },
      { ...signer, name: "Luis Peña", state: luis },
      { ...signer, name: "Ana Ruiz", state: "pending" },
    ],
    expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
    expired: false,
    signatures: reportOf([]),
  };
}

type Options = Parameters<typeof renderApp>[0];

export function startListing(
  known: readonly RememberedRound[],
  overrides: Partial<RoundsBackend> = {},
  options: Options = {},
) {
  let remembered = known;
  type Listener = Parameters<RoundsBackend["onChanged"]>[0];
  const listeners = new Set<Listener>();
  const openAgain = vi.fn<RoundsBackend["openAgain"]>(async (id) => {
    const round = known.find((one) => one.id === id) ?? MINUTES;
    remembered = remembered.map((one) => (one.id === id ? { ...one, news: false } : one));
    return sharedOf(round);
  });
  const forget = vi.fn(async (id: string) => {
    remembered = remembered.filter((one) => one.id !== id);
  });
  const backend = inMemoryRounds({
    list: async () => [...remembered],
    openAgain,
    forget,
    onChanged: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    ...overrides,
  });
  const user = userEvent.setup();
  renderApp({
    rounds: backend,
    pdfs: pdfsOf({
      "Acta.pdf": 1,
      "Contrato.pdf": 4,
      "Presupuesto.pdf": 1,
      "Convenio.pdf": 1,
      "otro.pdf": 2,
    }),
    documents: [document("otro.pdf")],
    ...options,
  });
  const change = async (
    rounds: readonly RememberedRound[],
    signed: readonly SomeoneSigned[] = [],
    completed: readonly CompletedRound[] = [],
  ) => {
    remembered = rounds;
    await act(async () => {
      for (const listener of listeners) listener(rounds, signed, completed);
    });
  };
  return { user, openAgain, forget, change, remember: (now: typeof known) => (remembered = now) };
}

export const center = () => screen.findByRole("region", { name: "Firmas conjuntas" });
export const tab = (name: string) => screen.findByRole("tab", { name, selected: true });
export const luisSigns: SomeoneSigned = {
  id: CONTRACT.id,
  documentName: "Contrato.pdf",
  name: "Luis Peña",
};
export const SIGNED = "Luis Peña ha firmado Contrato.pdf";
