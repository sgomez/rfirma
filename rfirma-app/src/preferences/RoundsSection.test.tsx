import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { inMemoryGoogleAccount, OWN_CLIENT } from "../rounds/googleAccount";
import type { RememberedRound } from "../rounds/round";
import { aRememberedRound } from "../rounds/testing/remembered";
import { openTab, renderView } from "./testing/harness";

async function open(
  googleAccount = inMemoryGoogleAccount(),
  rounds: readonly RememberedRound[] = [],
) {
  const user = userEvent.setup();
  renderView({ googleAccount, rounds });
  await openTab(user, "Firma conjunta");
  return user;
}

const unfold = (user: ReturnType<typeof userEvent.setup>) =>
  user.click(screen.getByRole("button", { name: "Usar mi propio cliente de Google" }));

const press = async (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(await screen.findByRole("button", { name }));

describe("the Google account in Preferences", () => {
  it("shows that there is no session, signs in and signs out", async () => {
    const user = await open();

    expect(await screen.findByText("Sin iniciar sesión")).toBeInTheDocument();
    await press(user, "Iniciar sesión…");
    expect(await screen.findByText("marta@example.com")).toBeInTheDocument();
    await press(user, "Cerrar sesión");

    expect(await screen.findByText("Sin iniciar sesión")).toBeInTheDocument();
  });

  it("says there is a session even if the address cannot be asked", async () => {
    await open(
      inMemoryGoogleAccount("signedIn", {
        email: () => Promise.reject({ situation: "driveUnreachable", detail: "offline" }),
      }),
    );

    expect(await screen.findByText("Sesión iniciada")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cerrar sesión" })).toBeEnabled();
  });

  it("warns that without a keyring the session ends on exit", async () => {
    await open(inMemoryGoogleAccount("signedInUntilExit"));

    expect(await screen.findByText("La sesión se cerrará al salir de rFirma.")).toBeInTheDocument();
  });

  it("can stop waiting for the browser", async () => {
    const cancelSignIn = vi.fn(async () => {});
    const user = await open(
      inMemoryGoogleAccount("signedOut", { signIn: () => new Promise(() => {}), cancelSignIn }),
    );

    await press(user, "Iniciar sesión…");
    await press(user, "Cancelar");

    expect(cancelSignIn).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Iniciar sesión…" })).toBeEnabled();
  });

  it("stops waiting for the browser when the section is left", async () => {
    const cancelSignIn = vi.fn(async () => {});
    const user = await open(
      inMemoryGoogleAccount("signedOut", { signIn: () => new Promise(() => {}), cancelSignIn }),
    );

    await press(user, "Iniciar sesión…");
    await openTab(user, "General");

    expect(cancelSignIn).toHaveBeenCalledOnce();
  });

  it("shows no session when asking for the address finds it revoked", async () => {
    const read = vi.fn().mockResolvedValueOnce("signedIn").mockResolvedValue("signedOut");
    await open(
      inMemoryGoogleAccount("signedIn", {
        read,
        email: () => Promise.reject({ situation: "googleSessionNeeded", detail: "revoked" }),
      }),
    );

    expect(await screen.findByText("Sin iniciar sesión")).toBeInTheDocument();
  });

  it("says why signing out failed", async () => {
    const user = await open(
      inMemoryGoogleAccount("signedIn", {
        signOut: () => Promise.reject({ situation: "unknown", detail: "keyring" }),
      }),
    );

    await press(user, "Cerrar sesión");

    expect(await screen.findByRole("alert")).toBeInTheDocument();
  });
});

describe("the own Google client in Preferences", () => {
  it("is folded, loads, and is removed", async () => {
    const user = await open();
    expect(screen.queryByRole("button", { name: "Elegir fichero…" })).not.toBeInTheDocument();

    await unfold(user);
    await press(user, "Elegir fichero…");
    expect(await screen.findByText(OWN_CLIENT)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cambiar…" })).toBeEnabled();
    await press(user, "Quitar");

    expect(await screen.findByRole("button", { name: "Elegir fichero…" })).toBeEnabled();
    expect(screen.queryByText(OWN_CLIENT)).not.toBeInTheDocument();
  });

  it("is shown unfolded when there is one", async () => {
    await open(inMemoryGoogleAccount("signedOut", {}, OWN_CLIENT));

    expect(await screen.findByText(OWN_CLIENT)).toBeInTheDocument();
  });

  it("stays as it was when no file is chosen", async () => {
    const user = await open(
      inMemoryGoogleAccount("signedOut", { chooseOwnClient: async () => null }),
    );

    await unfold(user);
    await press(user, "Elegir fichero…");

    expect(screen.getByRole("button", { name: "Elegir fichero…" })).toBeEnabled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it.each([
    ["Elegir fichero…", null],
    ["Cambiar…", OWN_CLIENT],
    ["Quitar", OWN_CLIENT],
  ])("asks before «%s» closes the session", async (name, own) => {
    const chooseOwnClient = vi.fn(async () => null);
    const removeOwnClient = vi.fn(async () => "signedOut" as const);
    const user = await open(
      inMemoryGoogleAccount("signedIn", { chooseOwnClient, removeOwnClient }, own),
    );
    await screen.findByText("marta@example.com");
    if (own === null) await unfold(user);
    const calls = () => chooseOwnClient.mock.calls.length + removeOwnClient.mock.calls.length;

    await press(user, name);
    expect(screen.getByRole("dialog", { name: "Se cerrará la sesión de Google" })).toBeVisible();
    await press(user, "Cancelar");
    expect(calls()).toBe(0);

    await press(user, name);
    await user.click(
      screen
        .getAllByRole("button", { name: name === "Quitar" ? "Quitar" : "Elegir fichero…" })
        .at(-1) as HTMLElement,
    );
    expect(calls()).toBe(1);
  });

  it.each([
    ["googleClientNotDesktop", "El fichero no es de una «aplicación de escritorio»"],
    ["googleClientFileInvalid", "El fichero no es el de un cliente de Google"],
  ])("says why a file is rejected: %s", async (situation, reason) => {
    const user = await open(
      inMemoryGoogleAccount("signedOut", {
        chooseOwnClient: () => Promise.reject({ situation, detail: "x" }),
      }),
    );

    await unfold(user);
    await press(user, "Elegir fichero…");

    expect(await screen.findByRole("alert")).toHaveTextContent(reason);
  });

  it("is explained and unfolded in a build without the client of rFirma", async () => {
    await open(inMemoryGoogleAccount("noClient"));

    expect(await screen.findByText("Esta versión necesita un cliente propio.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Iniciar sesión…" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Elegir fichero…" })).toBeEnabled();
  });
});

describe("changing the Google client with joint signings still shared", () => {
  const QUESTION = "¿Cambiar de cliente de Google?";
  const CLOSES = "Se cerrará la sesión de Google";
  const mine = (status: RememberedRound["status"]) =>
    aRememberedRound(`${status}.pdf`, { status, yours: true });
  const spied = (session: "signedIn" | "signedOut", own: string | null) => {
    const chooseOwnClient = vi.fn(async () => null);
    const removeOwnClient = vi.fn(async () => "signedOut" as const);
    return {
      account: inMemoryGoogleAccount(session, { chooseOwnClient, removeOwnClient }, own),
      calls: () => chooseOwnClient.mock.calls.length + removeOwnClient.mock.calls.length,
    };
  };

  it.each([
    ["Elegir fichero…", null, "signedOut"],
    ["Cambiar…", OWN_CLIENT, "signedOut"],
    ["Quitar", OWN_CLIENT, "signedOut"],
    ["Elegir fichero…", null, "signedIn"],
    ["Cambiar…", OWN_CLIENT, "signedIn"],
    ["Quitar", OWN_CLIENT, "signedIn"],
  ] as const)("warns before «%s» (own client: %s, %s)", async (name, own, session) => {
    const { account, calls } = spied(session, own);
    const user = await open(account, [mine("awaitsOthers"), mine("expired")]);
    await screen.findByText(session === "signedIn" ? "marta@example.com" : "Sin iniciar sesión");
    if (own === null) await unfold(user);

    await press(user, name);
    const dialog = screen.getByRole("dialog", { name: QUESTION });
    expect(dialog).toHaveTextContent(
      "Tienes 2 firmas conjuntas sin dejar de compartir. Para dejar de compartirlas tendrás que volver al cliente actual.",
    );
    if (session === "signedIn") expect(dialog).toHaveTextContent(CLOSES);
    else expect(dialog).not.toHaveTextContent(CLOSES);
    await user.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(dialog).not.toBeInTheDocument();
    expect(calls()).toBe(0);

    await press(user, name);
    await user.click(
      within(screen.getByRole("dialog", { name: QUESTION })).getByRole("button", {
        name: name === "Quitar" ? "Quitar" : "Elegir fichero…",
      }),
    );
    expect(calls()).toBe(1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it.each(["awaitsYou", "awaitsOthers", "expired", "signedByAll"] as const)(
    "counts one of the person that is %s, in the singular",
    async (status) => {
      const user = await open(spied("signedOut", OWN_CLIENT).account, [mine(status)]);

      await press(user, "Quitar");

      expect(screen.getByRole("dialog", { name: QUESTION })).toHaveTextContent(
        "Tienes una firma conjunta sin dejar de compartir. Para dejar de compartirla tendrás que volver al cliente actual.",
      );
    },
  );

  const NOT_COUNTED = [mine("noLongerShared"), aRememberedRound("Ajena.pdf")];

  it("does not ask for those of others nor for those no longer shared", async () => {
    const { account, calls } = spied("signedOut", OWN_CLIENT);
    const user = await open(account, NOT_COUNTED);

    await press(user, "Quitar");

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(calls()).toBe(1);
  });

  it("only says that the session closes when none of them counts", async () => {
    const user = await open(spied("signedIn", OWN_CLIENT).account, NOT_COUNTED);
    await screen.findByText("marta@example.com");

    await press(user, "Quitar");

    expect(screen.getByRole("dialog", { name: CLOSES })).not.toHaveTextContent("firma conjunta");
  });
});
