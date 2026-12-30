import { screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { type GoogleSession, inMemoryGoogleAccount } from "./rounds/googleAccount";
import {
  type CreatedRound,
  inMemoryRounds,
  type RoundsBackend,
  type SharedRound,
} from "./rounds/round";
import type { SigningBackend } from "./signing/flow";
import { previousSignatureOf, reportOf } from "./signing/testing/harness";
import { aCertificate, document, openPdf, pdfsOf, renderApp } from "./testing/harness";

const RECT = { x0: 250, y0: 50, x1: 450, y1: 100 };
const START = "Iniciar firma conjunta…";
const MINE = previousSignatureOf({
  name: "SOLER GIL MARTA",
  signingDate: { kind: "declared", at: "2026-01-02T10:32:00" },
});
const LINK = "rfirma://ronda/1rFk3Zq8LmN0pQ2sT4uV6wX8yZ0aB2cD4#k7Qm2xV9pL4tR8wZ1nB6cA";
const CREATED: CreatedRound = {
  link: LINK,
  expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
};

function aSigner(overrides: Partial<SigningBackend> = {}): SigningBackend {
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

function rounds(overrides: Partial<RoundsBackend> = {}) {
  return inMemoryRounds({
    organizer: vi.fn(async () => "SOLER GIL MARTA"),
    create: vi.fn(async () => CREATED),
    openMail: vi.fn(async () => {}),
    ...overrides,
  });
}

const SESSION_NEEDED = { situation: "googleSessionNeeded", detail: "no hay sesion" };

/** Un backend que no crea nada la primera vez, por falta de sesión. */
const signedOutRounds = () =>
  rounds({
    create: vi
      .fn<RoundsBackend["create"]>()
      .mockRejectedValueOnce(SESSION_NEEDED)
      .mockResolvedValue(CREATED),
  });

type Options = Parameters<typeof renderApp>[0];

/** Un PDF que la persona ya firmó, abierto otro día. */
async function reopenSigned(options: Options = {}) {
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
async function signNow(options: Options = {}) {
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
  expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument();
  await user.click(sign);
  await screen.findByRole("button", { name: "Abrir el PDF" });
  return user;
}

describe("offering to start a joint signing", () => {
  it("is offered right after signing and not before, for the document just signed", async () => {
    const backend = rounds();
    await signNow({ rounds: backend });

    expect(await screen.findByRole("button", { name: START })).toBeEnabled();
    expect(backend.organizer).toHaveBeenLastCalledWith(null);
  });

  it("is offered when a PDF already signed is opened again", async () => {
    const backend = rounds();
    await reopenSigned({ rounds: backend });

    expect(await screen.findByRole("button", { name: START })).toBeEnabled();
    expect(backend.organizer).toHaveBeenLastCalledWith("id-contrato-firmado.pdf");
  });

  it("is not offered when the PDF takes no more signatures", async () => {
    const backend = rounds({ organizer: vi.fn(async () => null) });
    await signNow({ rounds: backend });

    await waitFor(() => expect(backend.organizer).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument();
  });

  it("goes away with the tab of the document it was offered for", async () => {
    const user = await reopenSigned();
    await screen.findByRole("button", { name: START });

    await openPdf(user);

    await waitFor(() =>
      expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument(),
    );
  });
});

async function askNames(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: START }));
  return screen.findByRole("region", { name: "¿Quién más firma?" });
}

const nameFields = (column: HTMLElement) =>
  within(column)
    .getAllByRole("textbox")
    .map((field) => (field as HTMLInputElement).value);

describe("saying who else signs", () => {
  it("says who has signed, that it is experimental and who will be able to read it", async () => {
    const user = await signNow();
    const column = await askNames(user);

    expect(within(column).getByText("Experimental")).toBeInTheDocument();
    expect(within(column).getByText("SOLER GIL MARTA (tú)")).toBeInTheDocument();
    expect(within(column).getByText(/^Firmado, \d+:\d\d$/)).toBeInTheDocument();
    expect(
      within(column).getByText(
        "Se guarda cifrado en tu Google Drive. Quien tenga el enlace podrá leerlo y firmarlo.",
      ),
    ).toBeInTheDocument();
    expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeDisabled();
  });

  it("dates a signature of another day", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    expect(within(column).getByText("Firmado, 2 ene 2026")).toBeInTheDocument();
  });

  it("always leaves an empty field at the end, and takes people out", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    await user.type(within(column).getByRole("textbox", { name: "Persona 1" }), "Ana Ruiz");
    expect(nameFields(column)).toEqual(["Ana Ruiz", ""]);

    await user.click(within(column).getByRole("button", { name: "Quitar a Ana Ruiz" }));
    expect(nameFields(column)).toEqual([""]);
  });

  it("moves to the next person with Enter", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    await user.type(within(column).getByRole("textbox", { name: "Persona 1" }), "Ana Ruiz{Enter}");

    expect(within(column).getByRole("textbox", { name: "Persona 2" })).toHaveFocus();
  });

  it("spreads several pasted names, repeated ones included", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    await user.click(within(column).getByRole("textbox", { name: "Persona 1" }));
    await user.paste("Ana Ruiz\nAna Ruiz, Luis Peña;\r\n");

    expect(nameFields(column)).toEqual(["Ana Ruiz", "Ana Ruiz", "Luis Peña", ""]);
    expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeEnabled();
  });

  it("takes nine people at most", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    await user.click(within(column).getByRole("textbox", { name: "Persona 1" }));
    await user.paste(Array.from({ length: 10 }, (_, index) => `Persona ${index}`).join("\n"));

    expect(within(column).getByRole("alert")).toHaveTextContent("Máximo, 10 personas contigo.");
    expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeDisabled();
  });

  it("shows the signatures on the right without signing again, and goes back on cancel", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);

    expect(screen.getByRole("region", { name: "Firmas del documento" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument();

    await user.click(within(column).getByRole("button", { name: "Cancelar" }));
    expect(column).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: START })).toBeInTheDocument();
  });

  it("keeps the names while another document is in front", async () => {
    const user = await reopenSigned();
    const column = await askNames(user);
    await user.type(within(column).getByRole("textbox", { name: "Persona 1" }), "Ana Ruiz");

    await openPdf(user);
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "¿Quién más firma?" })).not.toBeInTheDocument(),
    );
    await user.click(screen.getByRole("tab", { name: "contrato-firmado.pdf" }));

    expect(nameFields(await screen.findByRole("region", { name: "¿Quién más firma?" }))).toEqual([
      "Ana Ruiz",
      "",
    ]);
  });
});

async function withNames(user: UserEvent, names = "Ana Ruiz\nLuis Peña") {
  const column = await askNames(user);
  await user.click(within(column).getByRole("textbox", { name: "Persona 1" }));
  await user.paste(names);
  return column;
}

async function createLink(user: UserEvent, names?: string) {
  const column = await withNames(user, names);
  await user.click(within(column).getByRole("button", { name: "Crear enlace" }));
  return column;
}

function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

describe("creating the link", () => {
  it("creates it with the names and tells the outcome in a dialog", async () => {
    const backend = rounds();
    const user = await reopenSigned({ rounds: backend });
    await createLink(user, "Ana Ruiz\n  Ana Ruiz ");

    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(dialog).toHaveTextContent("Tienen hasta el 5 de enero.");
    expect(backend.create).toHaveBeenCalledExactlyOnceWith(
      "id-contrato-firmado.pdf",
      ["Ana Ruiz", "Ana Ruiz"],
      expect.any(Function),
    );
  });

  it("creates it for the document just signed, which has no handle", async () => {
    const backend = rounds();
    const user = await signNow({ rounds: backend });
    await createLink(user);

    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(backend.create).toHaveBeenCalledWith(
      null,
      ["Ana Ruiz", "Luis Peña"],
      expect.any(Function),
    );
  });

  it("shows how far it goes, with the names and the other tabs locked", async () => {
    const gate = deferred<CreatedRound>();
    const user = await reopenSigned({
      rounds: rounds({
        create: async (_document, _guests, onProgress) => {
          onProgress({ done: 3, total: 12 });
          return gate.promise;
        },
      }),
    });
    await openPdf(user);
    await user.click(screen.getByRole("tab", { name: "contrato-firmado.pdf" }));
    const column = await createLink(user);

    const bar = await within(column).findByRole("progressbar", { name: "Creando el enlace…" });
    expect(bar).toHaveAttribute("aria-valuenow", "3");
    expect(bar).toHaveAttribute("aria-valuemax", "12");
    expect(within(column).getByRole("textbox", { name: "Persona 1" })).toBeDisabled();
    expect(screen.getByRole("tab", { name: "otro.pdf" })).toBeDisabled();

    gate.resolve(CREATED);
    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(screen.getByRole("tab", { name: "otro.pdf" })).toBeEnabled();
  });

  it("asks for the Google session only when there is none", async () => {
    const googleAccount = inMemoryGoogleAccount("signedIn");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const user = await reopenSigned({ googleAccount });
    await createLink(user);

    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(signIn).not.toHaveBeenCalled();
  });

  it("waits for Google in the browser, and creates the link once signed in", async () => {
    const gate = deferred<"signedIn">();
    const backend = signedOutRounds();
    const user = await reopenSigned({
      rounds: backend,
      googleAccount: inMemoryGoogleAccount("signedOut", { signIn: () => gate.promise }),
    });
    const column = await createLink(user);

    expect(await within(column).findByRole("status")).toHaveTextContent(
      "Entra en tu cuenta de Google en el navegador",
    );
    expect(backend.create).toHaveBeenCalledOnce();

    gate.resolve("signedIn");
    await screen.findByRole("dialog", { name: "Enlace creado" });
  });

  it("opens Google again, and only the last answer counts", async () => {
    const gates = [deferred<GoogleSession>(), deferred<GoogleSession>()];
    const answers = gates.map(({ promise }) => promise);
    const user = await reopenSigned({
      rounds: signedOutRounds(),
      googleAccount: inMemoryGoogleAccount("signedOut", {
        signIn: () => answers.shift() ?? Promise.reject(new Error("solo dos")),
      }),
    });
    const column = await createLink(user);
    await user.click(await within(column).findByRole("button", { name: "Volver a abrir" }));

    gates[0]?.resolve("signedOut");
    await waitFor(() => expect(answers).toHaveLength(0));
    expect(within(column).getByRole("status")).toHaveTextContent("Entra en tu cuenta");

    gates[1]?.resolve("signedIn");
    await screen.findByRole("dialog", { name: "Enlace creado" });
  });

  it("goes back to the names when the wait for Google is cancelled", async () => {
    const cancelSignIn = vi.fn(async () => {});
    const user = await reopenSigned({
      rounds: signedOutRounds(),
      googleAccount: inMemoryGoogleAccount("signedOut", {
        signIn: () => new Promise(() => {}),
        cancelSignIn,
      }),
    });
    const column = await createLink(user);
    await within(column).findByRole("button", { name: "Volver a abrir" });
    await user.click(within(column).getByRole("button", { name: "Cancelar" }));

    expect(cancelSignIn).toHaveBeenCalledOnce();
    expect(nameFields(column)).toEqual(["Ana Ruiz", "Luis Peña", ""]);
    expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeEnabled();
  });

  it("creates nothing if Google answers after the wait was cancelled", async () => {
    const gate = deferred<GoogleSession>();
    const backend = signedOutRounds();
    const user = await reopenSigned({
      rounds: backend,
      googleAccount: inMemoryGoogleAccount("signedOut", { signIn: () => gate.promise }),
    });
    const column = await createLink(user);
    await within(column).findByRole("button", { name: "Volver a abrir" });
    await user.click(within(column).getByRole("button", { name: "Cancelar" }));

    gate.resolve("signedIn");
    await new Promise((settled) => setTimeout(settled, 20));

    expect(backend.create).toHaveBeenCalledOnce();
  });

  it("goes back to the names when the person says no in the browser", async () => {
    const backend = signedOutRounds();
    const signIn = vi.fn(async () => "signedOut" as const);
    const user = await reopenSigned({
      rounds: backend,
      googleAccount: inMemoryGoogleAccount("signedOut", { signIn }),
    });
    const column = await createLink(user);

    await waitFor(() => expect(signIn).toHaveBeenCalledOnce());
    await waitFor(() =>
      expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeEnabled(),
    );
    expect(backend.create).toHaveBeenCalledOnce();
  });

  it("stops waiting for Google when its document is closed", async () => {
    const cancelSignIn = vi.fn(async () => {});
    const user = await reopenSigned({
      rounds: signedOutRounds(),
      googleAccount: inMemoryGoogleAccount("signedOut", {
        signIn: () => new Promise(() => {}),
        cancelSignIn,
      }),
    });
    const column = await createLink(user);
    await within(column).findByRole("button", { name: "Volver a abrir" });
    await user.click(screen.getByRole("button", { name: "Cerrar contrato-firmado.pdf" }));

    await waitFor(() => expect(cancelSignIn).toHaveBeenCalledOnce());
  });

  it("waits for Google for one document at a time", async () => {
    const user = await reopenSigned({
      rounds: rounds({ create: () => Promise.reject(SESSION_NEEDED) }),
      signer: aSigner({ previousSignatures: async () => reportOf([MINE]) }),
      googleAccount: inMemoryGoogleAccount("signedOut", { signIn: () => new Promise(() => {}) }),
    });
    const first = await createLink(user);
    await within(first).findByRole("button", { name: "Volver a abrir" });
    await openPdf(user);
    await waitFor(() => expect(first).not.toBeInTheDocument());
    const second = await createLink(user, "Iker Otxoa");
    await within(second).findByRole("button", { name: "Volver a abrir" });

    await user.click(screen.getByRole("tab", { name: "contrato-firmado.pdf" }));

    const column = await screen.findByRole("region", { name: "¿Quién más firma?" });
    await waitFor(() => expect(nameFields(column)).toEqual(["Ana Ruiz", "Luis Peña", ""]));
    expect(within(column).getByRole("button", { name: "Crear enlace" })).toBeEnabled();
  });

  it("does not share what was just signed if another document came to the front meanwhile", async () => {
    const gate = deferred<"signedIn">();
    const backend = signedOutRounds();
    const user = await signNow({
      rounds: backend,
      googleAccount: inMemoryGoogleAccount("signedOut", { signIn: () => gate.promise }),
    });
    const column = await createLink(user);
    await within(column).findByRole("button", { name: "Volver a abrir" });
    await openPdf(user);
    await waitFor(() => expect(column).not.toBeInTheDocument());

    gate.resolve("signedIn");
    await new Promise((settled) => setTimeout(settled, 20));
    expect(backend.create).toHaveBeenCalledOnce();
  });
});

describe("when the link cannot be created", () => {
  it("retries without a connection keeping the names", async () => {
    const create = vi
      .fn<RoundsBackend["create"]>()
      .mockRejectedValueOnce({ situation: "driveUnreachable", detail: "timeout" })
      .mockResolvedValue(CREATED);
    const user = await reopenSigned({ rounds: rounds({ create }) });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "Sin conexión. No se ha creado el enlace.",
    );
    expect(nameFields(column)).toEqual(["Ana Ruiz", "Luis Peña", ""]);

    await user.click(within(column).getByRole("button", { name: "Reintentar" }));
    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(create).toHaveBeenLastCalledWith(
      "id-contrato-firmado.pdf",
      ["Ana Ruiz", "Luis Peña"],
      expect.any(Function),
    );
  });

  it("offers another account when this one does not allow sharing links", async () => {
    const googleAccount = inMemoryGoogleAccount("signedIn");
    const signOut = vi.spyOn(googleAccount, "signOut");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const create = vi
      .fn<RoundsBackend["create"]>()
      .mockRejectedValueOnce({ situation: "driveLinkSharingForbidden", detail: "403" })
      .mockResolvedValue(CREATED);
    const user = await reopenSigned({ rounds: rounds({ create }), googleAccount });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "Tu cuenta de Google no deja compartir enlaces.",
    );
    await user.click(within(column).getByRole("button", { name: "Usar otra cuenta" }));

    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(signOut).toHaveBeenCalledOnce();
    expect(signIn).toHaveBeenCalledOnce();
  });

  it("explains a build without a Google client, and leads to Preferences keeping the names", async () => {
    const create = () => Promise.reject({ situation: "googleClientMissing", detail: "NoClient" });
    const user = await reopenSigned({
      rounds: rounds({ create }),
      googleAccount: inMemoryGoogleAccount("noClient"),
    });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "Esta versión de rFirma no puede entrar en Google por sí sola. Para crear enlaces, usa tu propio cliente de Google.",
    );
    await user.click(within(column).getByRole("button", { name: "Usar el mío…" }));
    expect(screen.getByRole("tab", { name: "Firma conjunta" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(await screen.findByRole("button", { name: "Elegir fichero…" })).toBeEnabled();
    await user.click(await screen.findByRole("button", { name: "Cerrar" }));

    expect(nameFields(await screen.findByRole("region", { name: "¿Quién más firma?" }))).toEqual([
      "Ana Ruiz",
      "Luis Peña",
      "",
    ]);
  });

  it("signs in again when the session is no longer good, once", async () => {
    const googleAccount = inMemoryGoogleAccount("signedIn");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const create = vi
      .fn<RoundsBackend["create"]>()
      .mockRejectedValue({ situation: "googleSessionNeeded", detail: "invalid_grant" });
    const user = await reopenSigned({ rounds: rounds({ create }), googleAccount });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent("Algo ha fallado");
    expect(signIn).toHaveBeenCalledOnce();
    expect(create).toHaveBeenCalledTimes(2);
  });

  it("does not open Google when the person denies the keychain", async () => {
    const googleAccount = inMemoryGoogleAccount("signedOut");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const create = () => Promise.reject({ situation: "roundKeyringClosed", detail: "denegado" });
    const user = await reopenSigned({ rounds: rounds({ create }), googleAccount });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent("El llavero");
    expect(signIn).not.toHaveBeenCalled();
  });

  it("says when the PDF is too large, which retrying does not fix", async () => {
    const create = () => Promise.reject({ situation: "roundDocumentTooLarge", detail: "11 MB" });
    const user = await reopenSigned({ rounds: rounds({ create }) });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "El PDF es demasiado grande para compartirlo",
    );
    expect(within(column).queryByRole("button", { name: "Reintentar" })).not.toBeInTheDocument();
  });
});

const MESSAGE = `Hay que firmar «contrato-firmado.pdf» antes del 5 de enero.

En el ordenador, abre rFirma, elige «Enlace…» en el menú «Abrir» y pega este mensaje:

${LINK}

Si no tienes rFirma: https://rfirma.com

No lo reenvíes: con el enlace, cualquiera puede leer el documento y firmarlo.`;

describe("the message with the link", () => {
  it("copies the whole message, the link on a line of its own", async () => {
    const user = await reopenSigned();
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });

    await user.click(within(dialog).getByRole("button", { name: "Copiar mensaje" }));

    expect(await within(dialog).findByRole("button", { name: "Copiado" })).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe(MESSAGE);
  });

  it("does not say it was copied when the clipboard refuses", async () => {
    const user = await reopenSigned();
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    const write = vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("no"));

    await user.click(within(dialog).getByRole("button", { name: "Copiar mensaje" }));

    expect(write).toHaveBeenCalledOnce();
    expect(within(dialog).queryByRole("button", { name: "Copiado" })).not.toBeInTheDocument();
  });

  it("opens the mail program with the same message", async () => {
    const backend = rounds();
    const user = await reopenSigned({ rounds: backend });
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });

    await user.click(within(dialog).getByRole("button", { name: "Enviar por correo" }));

    expect(backend.openMail).toHaveBeenCalledExactlyOnceWith(
      "Firma de «contrato-firmado.pdf»",
      MESSAGE,
    );
  });

  it("says when the mail program does not open", async () => {
    const openMail = () => Promise.reject({ situation: "unknown", detail: "no" });
    const user = await reopenSigned({ rounds: rounds({ openMail }) });
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });

    await user.click(within(dialog).getByRole("button", { name: "Enviar por correo" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "No se ha podido abrir el programa de correo. Copia el mensaje.",
    );
  });

  it("stays on the left once the dialog is closed, with who has signed", async () => {
    const backend = rounds();
    const user = await signNow({ rounds: backend });
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    await user.click(within(dialog).getByRole("button", { name: "Cerrar" }));

    expect(dialog).not.toBeInTheDocument();
    const column = screen.getByRole("region", { name: "Quién firma" });
    expect(within(column).getByText("1 de 3 firmas")).toBeInTheDocument();
    expect(within(column).getByText("Hasta el 5 de enero")).toBeInTheDocument();
    const people = within(column).getAllByRole("listitem");
    expect(people).toHaveLength(3);
    expect(people[0]).toHaveTextContent("SOLER GIL MARTA (tú)");
    expect(people[1]).toHaveTextContent("Ana RuizSin firmar");
    expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument();

    await user.click(within(column).getByRole("button", { name: "Copiar mensaje con el enlace" }));
    expect(await navigator.clipboard.readText()).toBe(MESSAGE);
    await user.click(within(column).getByRole("button", { name: "Enviar por correo" }));
    expect(backend.openMail).toHaveBeenCalledOnce();
  });

  it("is still there on coming back to its tab after sharing what was just signed", async () => {
    const user = await signNow();
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    await user.click(within(dialog).getByRole("button", { name: "Cerrar" }));
    await openPdf(user);
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Quién firma" })).not.toBeInTheDocument(),
    );

    await user.click(screen.getByRole("tab", { name: "contrato.pdf" }));

    expect(await screen.findByRole("region", { name: "Quién firma" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Firmas del documento" })).toBeInTheDocument();
  });
});

describe("once the link exists", () => {
  const SHARED: SharedRound = {
    id: "ronda",
    documentName: "contrato-firmado.pdf",
    signers: [
      { name: "SOLER GIL MARTA", organizer: true, state: "signed", signature: 0 },
      { name: "Ana Ruiz", organizer: false, state: "pending", signature: null },
    ],
    expiresAt: CREATED.expiresAt,
    expired: false,
    signatures: reportOf([MINE]),
  };

  it("does not leave the document that came to the front while Google was asked", async () => {
    const google = inMemoryGoogleAccount("signedOut");
    const gate = deferred<GoogleSession>();
    google.signIn = () => gate.promise;
    const user = await reopenSigned({
      rounds: { ...signedOutRounds(), open: async () => SHARED },
      googleAccount: google,
    });
    await createLink(user);
    await openPdf(user);
    await screen.findByRole("tab", { name: "otro.pdf", selected: true });

    gate.resolve("signedIn");

    await waitFor(() =>
      expect(screen.getByRole("tab", { name: "contrato-firmado.pdf" })).toBeEnabled(),
    );
    expect(screen.getByRole("tab", { name: "otro.pdf" })).toHaveAttribute("aria-selected", "true");
    await user.click(screen.getByRole("tab", { name: "contrato-firmado.pdf" }));
    expect(await screen.findByRole("dialog", { name: "Enlace creado" })).toBeInTheDocument();
  });

  it("turns the tab into the one of the shared document, with its message", async () => {
    const open = vi.fn(async () => SHARED);
    const user = await reopenSigned({ rounds: rounds({ open }) });

    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });

    expect(open).toHaveBeenCalledWith(LINK);
    await user.click(within(dialog).getByRole("button", { name: "Copiar mensaje" }));
    expect(await navigator.clipboard.readText()).toContain(LINK);
    await user.click(within(dialog).getByRole("button", { name: "Cerrar" }));
    expect(screen.getAllByRole("tab")).toHaveLength(1);
    expect(screen.getByRole("tab", { name: "contrato-firmado.pdf" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    const column = screen.getByRole("region", { name: "Quién firma" });
    expect(within(column).getByRole("button", { name: "Más acciones" })).toBeInTheDocument();
    expect(
      within(column).getByRole("button", { name: "Copiar mensaje con el enlace" }),
    ).toBeInTheDocument();
  });
});
