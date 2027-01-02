import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { inMemoryGoogleAccount } from "./rounds/googleAccount";
import {
  inMemoryRounds,
  type RememberedRound,
  type RoundSigner,
  type RoundsBackend,
  type SharedRound,
} from "./rounds/round";
import { CONTRACT, column, openShared } from "./rounds/testing/harness";
import { aRememberedRound } from "./rounds/testing/remembered";
import type { SignedDocumentOpener } from "./signing/destination";
import { pdfsOf, renderApp } from "./testing/harness";

const LINK = "rfirma://ronda/abc#def";
const COPY = "Copiar mensaje con el enlace";
const MAIL = "Enviar por correo";
const STOP = "Dejar de compartir…";
const SAVE = "Guardar PDF firmado…";

const signersIn = (states: readonly RoundSigner["state"][]): SharedRound["signers"] =>
  CONTRACT.signers.map((each, position) => ({ ...each, state: states[position] ?? "pending" }));

const HALF: SharedRound = { ...CONTRACT, signers: signersIn(["signed", "pending", "pending"]) };
const FULL: SharedRound = {
  ...CONTRACT,
  signers: signersIn(["signed", "signed", "signed", "signed"]),
};

const remembered = (yours: boolean, extra: Partial<RememberedRound> = {}) =>
  aRememberedRound("Contrato.pdf", { id: CONTRACT.id, yours, ...extra });

interface Start {
  round?: SharedRound;
  yours?: boolean;
  overrides?: Partial<RoundsBackend>;
  options?: Parameters<typeof renderApp>[0];
}

async function openIt({ round = HALF, yours = true, overrides = {}, options = {} }: Start = {}) {
  const user = userEvent.setup();
  const backend = inMemoryRounds({
    list: async () => [remembered(yours)],
    open: async () => round,
    shareAgain: vi.fn(async () => ({ link: LINK, expiresAt: round.expiresAt })),
    stopSharing: vi.fn(async () => {}),
    openMail: vi.fn(async () => {}),
    ...overrides,
  });
  renderApp({
    rounds: backend,
    pdfs: pdfsOf({ "Contrato.pdf": 4 }),
    googleAccount: inMemoryGoogleAccount("signedIn"),
    ...options,
  });
  await openShared(user);
  return { user, backend };
}

const moreActions = async () =>
  within(await column()).findByRole("button", { name: "Más acciones" });

describe("following a document one shares", () => {
  it("offers the message, the mail and stopping only to who organizes it", async () => {
    const { user } = await openIt();
    const own = await column();

    expect(await within(own).findByRole("button", { name: COPY })).toBeInTheDocument();
    expect(within(own).getByRole("button", { name: MAIL })).toBeInTheDocument();
    await user.click(await moreActions());
    expect(screen.getByRole("menuitem", { name: STOP })).toBeInTheDocument();
  });

  it("offers none of them to a guest", async () => {
    await openIt({ yours: false });
    const theirs = await column();

    expect(within(theirs).queryByRole("button", { name: COPY })).not.toBeInTheDocument();
    expect(within(theirs).queryByRole("button", { name: MAIL })).not.toBeInTheDocument();
    expect(within(theirs).queryByRole("button", { name: "Más acciones" })).not.toBeInTheDocument();
  });

  it("copies the whole message again and opens the mail program with it", async () => {
    const { user, backend } = await openIt();

    await user.click(await within(await column()).findByRole("button", { name: COPY }));

    expect(await navigator.clipboard.readText()).toContain(`\n\n${LINK}\n\n`);
    expect(await within(await column()).findByRole("button", { name: "Copiado" })).toBeVisible();
    await user.click(within(await column()).getByRole("button", { name: MAIL }));
    expect(backend.openMail).toHaveBeenCalledOnce();
  });

  it("shows the organizer as signed, without asking who they are", async () => {
    await openIt();
    const own = await column();

    await waitFor(() => expect(within(own).getByText("Marta Soler (tú)")).toBeInTheDocument());
    expect(within(own).queryByText("¿Quién eres?")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
  });

  it("keeps only stopping once it has expired", async () => {
    const { user } = await openIt({ round: { ...HALF, expired: true } });
    const own = await column();

    await user.click(await moreActions());

    expect(screen.getByRole("menuitem", { name: STOP })).toBeInTheDocument();
    expect(within(own).queryByRole("button", { name: COPY })).not.toBeInTheDocument();
    expect(within(own).queryByRole("button", { name: MAIL })).not.toBeInTheDocument();
  });
});

describe("saving the PDF everyone has signed", () => {
  const SAVED = { id: "guardado", name: "Contrato.pdf", path: "/home/x/Documentos/Contrato.pdf" };

  it.each([
    ["who organizes it", true],
    ["a guest", false],
  ])("lets %s save it and then open it", async (_who, yours) => {
    const save = vi.fn(async () => SAVED);
    const opener: SignedDocumentOpener = {
      openDocument: vi.fn(async () => {}),
      openFolder: vi.fn(async () => {}),
    };
    const { user } = await openIt({
      round: FULL,
      yours,
      overrides: { save },
      options: { opener },
    });

    await user.click(await screen.findByRole("button", { name: SAVE }));

    expect(save).toHaveBeenCalledWith(CONTRACT.id);
    expect(await screen.findByText("Guardado en Documentos")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Abrir el PDF" }));
    expect(opener.openDocument).toHaveBeenCalledWith("guardado");
  });

  it("is not offered while someone is missing", async () => {
    await openIt();

    expect(await screen.findByRole("region", { name: "Firmas del documento" })).toBeVisible();
    expect(screen.queryByRole("button", { name: SAVE })).not.toBeInTheDocument();
  });

  it("stays as it was when the save dialog is closed", async () => {
    const { user } = await openIt({ round: FULL, overrides: { save: async () => null } });

    await user.click(await screen.findByRole("button", { name: SAVE }));

    expect(screen.getByRole("button", { name: SAVE })).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Abrir el PDF" })).not.toBeInTheDocument();
  });

  it("says why it could not be saved", async () => {
    const save = () => Promise.reject({ situation: "driveUnreachable", detail: "sin red" });
    const { user } = await openIt({ round: FULL, overrides: { save } });

    await user.click(await screen.findByRole("button", { name: SAVE }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Sin conexión");
  });
});

describe("stopping sharing", () => {
  const ask = async (user: ReturnType<typeof userEvent.setup>) => {
    await user.click(await moreActions());
    await user.click(screen.getByRole("menuitem", { name: STOP }));
    return screen.findByRole("alertdialog", { name: "¿Dejar de compartir?" });
  };

  it("asks first, saying that the signatures of the others are lost", async () => {
    const { user, backend } = await openIt();

    const dialog = await ask(user);

    expect(dialog).toHaveTextContent(
      "Se borrará la carpeta de tu Google Drive, el enlace dejará de funcionar y se perderán las firmas de los demás.",
    );
    await user.click(within(dialog).getByRole("button", { name: "Volver" }));
    expect(dialog).not.toBeInTheDocument();
    expect(backend.stopSharing).not.toHaveBeenCalled();
  });

  it("asks, once everyone has signed, to save the PDF and send it before the folder is deleted", async () => {
    const { user } = await openIt({ round: FULL });

    expect(await ask(user)).toHaveTextContent(
      "Se borrará la carpeta de tu Google Drive. Guarda antes el PDF firmado y mándaselo a los demás: quien no lo tenga ya no podrá descargarlo.",
    );
  });

  it("stops and closes the tab", async () => {
    const { user, backend } = await openIt();

    await user.click(within(await ask(user)).getByRole("button", { name: "Dejar de compartir" }));

    expect(backend.stopSharing).toHaveBeenCalledWith(CONTRACT.id);
    await waitFor(() => expect(screen.queryByRole("tab")).not.toBeInTheDocument());
  });

  it("signs in when there is no Google session, and then stops", async () => {
    const googleAccount = inMemoryGoogleAccount("signedOut");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const stopSharing = vi
      .fn<RoundsBackend["stopSharing"]>()
      .mockRejectedValueOnce({ situation: "googleSessionNeeded", detail: "no hay sesion" })
      .mockResolvedValue();
    const { user } = await openIt({ overrides: { stopSharing }, options: { googleAccount } });

    await user.click(within(await ask(user)).getByRole("button", { name: "Dejar de compartir" }));

    await waitFor(() => expect(stopSharing).toHaveBeenCalledTimes(2));
    expect(signIn).toHaveBeenCalledOnce();
  });

  it("does not open Google when the person denies the keychain", async () => {
    const googleAccount = inMemoryGoogleAccount("signedOut");
    const signIn = vi.spyOn(googleAccount, "signIn");
    const stopSharing = () =>
      Promise.reject({ situation: "keyringAccessDenied", detail: "denegado" });
    const { user } = await openIt({ overrides: { stopSharing }, options: { googleAccount } });
    const dialog = await ask(user);

    await user.click(within(dialog).getByRole("button", { name: "Dejar de compartir" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "No has dado acceso al llavero",
    );
    expect(signIn).not.toHaveBeenCalled();
  });

  it("says to use the account and the client of the link when this session does not reach it", async () => {
    const stopSharing = () => Promise.reject({ situation: "driveFolderOutOfReach", detail: "404" });
    const { user } = await openIt({ overrides: { stopSharing } });
    const dialog = await ask(user);

    await user.click(within(dialog).getByRole("button", { name: "Dejar de compartir" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "No se puede dejar de compartir con esta sesión de Google. Usa la cuenta y el cliente de Google con los que creaste el enlace.",
    );
    expect(screen.getByRole("tab", { name: "Contrato.pdf" })).toBeInTheDocument();
  });

  it("says why it could not stop, and keeps the tab", async () => {
    const stopSharing = () => Promise.reject({ situation: "driveUnreachable", detail: "sin red" });
    const { user } = await openIt({ overrides: { stopSharing } });
    const dialog = await ask(user);

    await user.click(within(dialog).getByRole("button", { name: "Dejar de compartir" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Sin conexión");
    expect(screen.getByRole("tab", { name: "Contrato.pdf" })).toBeInTheDocument();
  });
});

describe("one of the person in the list", () => {
  const start = (status: RememberedRound["status"]) => {
    let known = [remembered(true, { status })];
    const forget = vi.fn(async () => {
      known = [];
    });
    const listeners = new Set<Parameters<RoundsBackend["onChanged"]>[0]>();
    const onChanged: RoundsBackend["onChanged"] = (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    };
    renderApp({ rounds: inMemoryRounds({ list: async () => known, forget, onChanged }) });
    const change = async (to: RememberedRound["status"]) => {
      known = [remembered(true, { status: to })];
      await act(async () => {
        for (const listener of listeners) listener(known, [], []);
      });
    };
    return { user: userEvent.setup(), forget, change };
  };
  const list = () => screen.findByRole("region", { name: "Firmas conjuntas" });
  const REMOVE = "Quitar Contrato.pdf de la lista";

  it("is removed with the keyboard once it is no longer shared", async () => {
    const { user, forget } = start("noLongerShared");

    within(await list())
      .getByRole("button", { name: REMOVE })
      .focus();
    await user.keyboard("{Enter}");

    expect(forget).toHaveBeenCalledExactlyOnceWith(CONTRACT.id);
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Firmas conjuntas" })).not.toBeInTheDocument(),
    );
  });

  it.each(["awaitsOthers", "expired", "signedByAll"] as const)(
    "cannot be removed while it is %s, still shared",
    async (status) => {
      start(status);

      expect(within(await list()).queryByRole("button", { name: REMOVE })).not.toBeInTheDocument();
    },
  );

  it("counts for the warning before changing the Google client, which stays as it was asked", async () => {
    const { user, change } = start("awaitsOthers");
    await list();
    await user.click(screen.getByRole("button", { name: "Menú" }));
    await user.click(screen.getByRole("menuitem", { name: "Preferencias…" }));
    await user.click(screen.getByRole("tab", { name: "Firma conjunta" }));
    await user.click(screen.getByRole("button", { name: "Usar mi propio cliente de Google" }));

    await user.click(screen.getByRole("button", { name: "Elegir fichero…" }));

    const dialog = screen.getByRole("dialog", { name: "¿Cambiar de cliente de Google?" });
    await change("noLongerShared");
    expect(dialog).toHaveAccessibleName("¿Cambiar de cliente de Google?");
    expect(dialog).toHaveTextContent("Tienes una firma conjunta sin dejar de compartir.");
    expect(dialog).not.toHaveTextContent("Se cerrará la sesión de Google");
  });
});
