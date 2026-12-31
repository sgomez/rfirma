import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { type GoogleSession, inMemoryGoogleAccount } from "./rounds/googleAccount";
import type { CreatedRound, RoundsBackend, SharedRound } from "./rounds/round";
import {
  askNames,
  CREATED,
  createLink,
  deferred,
  LINK,
  MB,
  MINE,
  nameFields,
  reopenSigned,
  rounds,
  roundsWeighing,
  START,
  sharing,
  signedOutRounds,
  signNow,
} from "./rounds/testing/startRound";
import { reportOf } from "./signing/testing/harness";
import { openPdf } from "./testing/harness";

describe("offering to start a joint signing", () => {
  it("is offered right after signing, for the document just signed", async () => {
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
    const organizer = async (document: string | null) =>
      document === "id-otro.pdf" ? null : sharing({ kind: "signing", name: "SOLER GIL MARTA" });
    const user = await reopenSigned({ rounds: rounds({ organizer }) });
    await screen.findByRole("button", { name: START });

    await openPdf(user);

    await waitFor(() =>
      expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument(),
    );
  });
});

describe("a PDF that does not fit in a joint signing", () => {
  const WHY = "Este PDF ocupa 32 MB. Para una firma conjunta, 25 MB como mucho.";

  async function expectBlocked(why: string) {
    const button = await screen.findByRole("button", { name: START });
    expect(button).toBeDisabled();
    expect(button).toHaveAccessibleDescription(why);
    expect(screen.getByText(why)).toBeVisible();
  }

  it("says so under the disabled button right after signing", async () => {
    await signNow({ rounds: roundsWeighing(32 * MB) });

    await expectBlocked(WHY);
  });

  it("says the same when the signed PDF is opened again", async () => {
    await reopenSigned({ rounds: roundsWeighing(32 * MB) });

    await expectBlocked(WHY);
  });

  it("never shows two equal figures for a PDF one byte over", async () => {
    await reopenSigned({ rounds: roundsWeighing(25 * MB + 1) });

    await expectBlocked("Este PDF ocupa 25,1 MB. Para una firma conjunta, 25 MB como mucho.");
  });

  it("says nothing about the size of a PDF that just fits", async () => {
    await reopenSigned({ rounds: roundsWeighing(25 * MB) });

    const button = await screen.findByRole("button", { name: START });
    expect(button).toBeEnabled();
    expect(button).not.toHaveAccessibleDescription();
    expect(screen.queryByText(/MB/)).not.toBeInTheDocument();
  });
});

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
      true,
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
      true,
      expect.any(Function),
    );
  });

  it("shows how far it goes, with the names and the other tabs locked", async () => {
    const gate = deferred<CreatedRound>();
    const user = await reopenSigned({
      rounds: rounds({
        create: async (_document, _guests, _organizerSigns, onProgress) => {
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
      true,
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

  it("says when the PDF is too large, which retrying does not fix", async () => {
    const create = () => Promise.reject({ situation: "roundDocumentTooLarge", detail: "11 MB" });
    const user = await reopenSigned({ rounds: rounds({ create }) });
    const column = await createLink(user);

    const alert = await within(column).findByRole("alert");
    expect(alert).toHaveTextContent("El PDF es demasiado grande para compartirlo");
    expect(alert).toHaveTextContent("Puede ocupar 25 MB como mucho.");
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

  it("offers to update the one that could not be opened, without announcing it again", async () => {
    const thrown = { situation: "driveUnreachable", detail: "x" };
    const open = vi
      .fn<RoundsBackend["open"]>()
      .mockRejectedValueOnce(thrown)
      .mockRejectedValueOnce(thrown)
      .mockResolvedValue(SHARED);
    const clock = () => new Date(2026, 0, 3, 11, 4);
    const user = await reopenSigned({ rounds: rounds({ open }), clock });
    await createLink(user);
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    await user.click(within(dialog).getByRole("button", { name: "Cerrar" }));
    const column = () => within(screen.getByRole("region", { name: "Quién firma" }));
    expect(column().getByText("Actualizado a las 11:04")).toBeInTheDocument();

    await user.click(column().getByRole("button", { name: "Actualizar" }));
    expect(await column().findByRole("alert")).toHaveTextContent(
      "Sin conexión. Actualizado a las 11:04",
    );
    await user.click(column().getByRole("button", { name: "Actualizar" }));

    expect(await column().findByRole("button", { name: "Más acciones" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: "Enlace creado" })).not.toBeInTheDocument();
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
