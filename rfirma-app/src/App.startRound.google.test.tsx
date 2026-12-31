import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { type GoogleSession, inMemoryGoogleAccount } from "./rounds/googleAccount";
import type { RoundsBackend } from "./rounds/round";
import {
  aSigner,
  createLink,
  deferred,
  MINE,
  nameFields,
  reopenSigned,
  rounds,
  SESSION_NEEDED,
  sharing,
  signedOutRounds,
  signNow,
} from "./rounds/testing/startRound";
import { reportOf } from "./signing/testing/harness";
import { openPdf } from "./testing/harness";

describe("signing in to Google to create the link", () => {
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
      rounds: rounds({
        organizer: async () => sharing({ kind: "signing", name: "SOLER GIL MARTA" }),
        create: () => Promise.reject(SESSION_NEEDED),
      }),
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
    const create = () => Promise.reject({ situation: "keyringAccessDenied", detail: "denegado" });
    const user = await reopenSigned({ rounds: rounds({ create }), googleAccount });
    const column = await createLink(user);

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "No has dado acceso al llavero",
    );
    expect(signIn).not.toHaveBeenCalled();
  });
});
