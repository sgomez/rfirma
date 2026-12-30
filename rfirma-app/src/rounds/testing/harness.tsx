//! El documento compartido y los pasos de abrirlo con su enlace que comparten las pruebas de `App`.

import { screen } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { previousSignatureOf, reportOf } from "../../signing/testing/harness";
import type { RoundSigner, SharedRound } from "../round";

export const MESSAGE = "Hay que firmar «Contrato.pdf»\n\nrfirma://ronda/abc#def";
export const EXPIRES_AT = new Date(2027, 0, 5, 12).getTime() / 1000;

const signer = (name: string, overrides: Partial<RoundSigner> = {}): RoundSigner => ({
  name,
  organizer: false,
  state: "pending",
  signature: null,
  ...overrides,
});

export const CONTRACT: SharedRound = {
  id: "contrato",
  documentName: "Contrato.pdf",
  signers: [
    signer("Marta Soler", { organizer: true, state: "signed", signature: 0 }),
    signer("Ana Ruiz"),
    signer("Ana Ferrer", { state: "signing" }),
    signer("Luis Peña", { state: "signed", signature: 1 }),
  ],
  expiresAt: EXPIRES_AT,
  expired: false,
  signatures: reportOf([
    previousSignatureOf({
      name: "SOLER GIL MARTA",
      signingDate: { kind: "declared", at: "2026-01-02T10:32:00" },
    }),
    previousSignatureOf({
      name: "PEÑA GIL LUIS",
      signingDate: { kind: "declared", at: "2026-01-03T10:58:00" },
    }),
  ]),
};

export const dialog = () => screen.findByRole("dialog", { name: "Abrir enlace" });
export const field = () =>
  screen.findByRole("textbox", { name: "Pega el mensaje que has recibido" });
export const column = () => screen.findByRole("region", { name: "Quién firma" });

export async function askForLink(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(screen.getByRole("menuitem", { name: "Enlace…" }));
  return dialog();
}

export async function paste(user: UserEvent, text = MESSAGE) {
  await user.clear(await field());
  await user.click(await field());
  await user.paste(text);
}

export async function openShared(user: UserEvent, name = "Contrato.pdf") {
  await askForLink(user);
  await paste(user);
  await screen.findByRole("tab", { name, selected: true });
}
