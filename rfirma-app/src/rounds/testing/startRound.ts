//! Andamiaje de las pruebas de iniciar una firma conjunta: el documento firmado, quién más firma y crear el enlace.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { expect, vi } from "vitest";
import type { SigningBackend } from "../../signing/flow";
import { previousSignatureOf, reportOf } from "../../signing/testing/harness";
import { aCertificate, document, openPdf, pdfsOf, renderApp } from "../../testing/harness";
import { inMemoryGoogleAccount } from "../googleAccount";
import {
  type CreatedRound,
  inMemoryRounds,
  type RoundOrganizer,
  type RoundsBackend,
} from "../round";

const RECT = { x0: 250, y0: 50, x1: 450, y1: 100 };
export const START = "Iniciar firma conjunta…";
export const MINE = previousSignatureOf({
  name: "SOLER GIL MARTA",
  signingDate: { kind: "declared", at: "2026-01-02T10:32:00" },
});
export const LINK = "rfirma://ronda/1rFk3Zq8LmN0pQ2sT4uV6wX8yZ0aB2cD4#k7Qm2xV9pL4tR8wZ1nB6cA";
export const CREATED: CreatedRound = {
  link: LINK,
  expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
};

export function aSigner(overrides: Partial<SigningBackend> = {}): SigningBackend {
  return {
    presign: async () => ({ ok: true, value: { kind: "typedOnScreen" } }),
    sign: async () => ({ ok: true, value: undefined }),
    postsign: async () => ({
      ok: true,
      value: { name: "contrato-firmado.pdf", folder: "Documentos", sizeBytes: 1200 },
    }),
    padesLowerLeft: async (placement) => [placement.rect[0], placement.rect[1]],
    previousSignatures: async () => reportOf([]),
    signedDocumentSignatures: async () => reportOf([MINE]),
    discard: async () => {},
    ...overrides,
  };
}

export const MB = 1024 * 1024;

/** Un PDF organizado así, que cabe salvo que se diga lo que ocupa. */
export const sharing = (organizer: RoundOrganizer, bytes = 1200) => ({
  organizer,
  bytes,
  largest: 25 * MB,
});

/** Un backend para el que cualquier PDF ocupa eso y la persona ya lo ha firmado. */
export const roundsWeighing = (bytes: number) =>
  rounds({
    organizer: vi.fn(async () => sharing({ kind: "signing", name: "SOLER GIL MARTA" }, bytes)),
  });

export function rounds(overrides: Partial<RoundsBackend> = {}) {
  return inMemoryRounds({
    organizer: vi.fn(async (document: string | null) =>
      // Los que aún no llevan su firma se organizan sin firmar.
      sharing(
        document === "id-contrato.pdf" || document === "id-otro.pdf"
          ? { kind: "withoutSigning" }
          : { kind: "signing", name: "SOLER GIL MARTA" },
      ),
    ),
    create: vi.fn(async () => CREATED),
    openMail: vi.fn(async () => {}),
    ...overrides,
  });
}

export const SESSION_NEEDED = { situation: "googleSessionNeeded", detail: "no hay sesion" };

/** Un backend que no crea nada la primera vez, por falta de sesión. */
export const signedOutRounds = () =>
  rounds({
    create: vi
      .fn<RoundsBackend["create"]>()
      .mockRejectedValueOnce(SESSION_NEEDED)
      .mockResolvedValue(CREATED),
  });

type Options = Parameters<typeof renderApp>[0];

/** Un PDF que la persona ya firmó, abierto otro día. */
export async function reopenSigned(options: Options = {}) {
  const user = userEvent.setup();
  renderApp({
    documents: [document("contrato-firmado.pdf"), document("otro.pdf")],
    pdfs: pdfsOf({ "contrato-firmado.pdf": 2, "otro.pdf": 1 }),
    signer: aSigner({
      previousSignatures: async (id) => reportOf(id === "id-contrato-firmado.pdf" ? [MINE] : []),
    }),
    rounds: rounds(),
    googleAccount: inMemoryGoogleAccount("signedIn"),
    ...options,
  });
  await openPdf(user);
  await screen.findByRole("region", { name: "Panel de firma" });
  return user;
}

/** Un PDF sin firmar que se firma delante. */
export async function signNow(options: Options = {}) {
  const user = userEvent.setup();
  renderApp({
    documents: [
      document("contrato.pdf", { placement: { rect: RECT, pages: "all" } }),
      document("otro.pdf"),
    ],
    pdfs: pdfsOf({ "contrato.pdf": 2, "otro.pdf": 1 }),
    certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    signer: aSigner(),
    rounds: rounds(),
    googleAccount: inMemoryGoogleAccount("signedIn"),
    ...options,
  });
  await openPdf(user);
  const sign = await screen.findByRole("button", { name: "Firmar" });
  await waitFor(() => expect(sign).toBeEnabled());
  await user.click(sign);
  await screen.findByRole("button", { name: "Abrir el PDF" });
  return user;
}

export async function askNames(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: START }));
  return screen.findByRole("region", { name: "¿Quién más firma?" });
}

export const nameFields = (column: HTMLElement) =>
  within(column)
    .getAllByRole("textbox")
    .map((field) => (field as HTMLInputElement).value);

async function withNames(user: UserEvent, names = "Ana Ruiz\nLuis Peña") {
  const column = await askNames(user);
  await user.click(within(column).getByRole("textbox", { name: "Persona 1" }));
  await user.paste(names);
  return column;
}

export async function createLink(user: UserEvent, names?: string) {
  const column = await withNames(user, names);
  await user.click(within(column).getByRole("button", { name: "Crear enlace" }));
  return column;
}

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
