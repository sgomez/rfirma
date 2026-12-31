import { screen, waitFor, within } from "@testing-library/react";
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
import { reportOf } from "./signing/testing/harness";
import { aCertificate, pdfsOf, renderApp } from "./testing/harness";

const LINK = "rfirma://ronda/abc#def";
const COPY = "Copiar mensaje con el enlace";
const MAIL = "Enviar por correo";
const STOP = "Dejar de compartir…";
const SAVE = "Guardar PDF firmado…";

const GUESTS = CONTRACT.signers.slice(1);

const guestsIn = (states: readonly RoundSigner["state"][]): SharedRound["signers"] =>
  GUESTS.map((each, position) => ({
    ...each,
    state: states[position] ?? "pending",
    signature: null,
  }));

const EMPTY: SharedRound = { ...CONTRACT, signers: guestsIn([]), signatures: reportOf([]) };
const ONE_LEFT: SharedRound = { ...CONTRACT, signers: guestsIn(["signed", "signed"]) };
const FULL: SharedRound = { ...CONTRACT, signers: guestsIn(["signed", "signed", "signed"]) };

const theirs = (round: SharedRound): RememberedRound =>
  aRememberedRound("Contrato.pdf", {
    id: round.id,
    yours: true,
    missing: round.signers.filter(({ state }) => state !== "signed").length,
  });

function start(round: SharedRound, overrides: Partial<RoundsBackend> = {}) {
  const user = userEvent.setup();
  const backend = inMemoryRounds({
    list: async () => [theirs(round)],
    open: async () => round,
    openAgain: async () => round,
    participant: async () => ({ signer: null, signs: false, signed: false }),
    shareAgain: async () => ({ link: LINK, expiresAt: round.expiresAt }),
    ...overrides,
  });
  renderApp({
    rounds: backend,
    certificates: { list: async () => [aCertificate] },
    pdfs: pdfsOf({ "Contrato.pdf": 4 }),
    googleAccount: inMemoryGoogleAccount("signedIn"),
  });
  return { user, backend };
}

const row = () => screen.findByRole("button", { name: /^Contrato\.pdf/ });

async function reopen(round: SharedRound, overrides: Partial<RoundsBackend> = {}) {
  const started = start(round, overrides);
  await started.user.click(await row());
  await screen.findByRole("tab", { name: "Contrato.pdf", selected: true });
  return started;
}

const signatures = () => screen.findByRole("region", { name: "Firmas del documento" });
const noSignatures = () => screen.findByText("Sin firmas");
const copy = async () => within(await column()).findByRole("button", { name: COPY });

function expectNothingToSign() {
  expect(screen.queryByRole("combobox", { name: "¿Quién eres?" })).not.toBeInTheDocument();
  expect(screen.queryByRole("combobox", { name: /certificado/i })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
}

describe("following a shared document one organizes without signing", () => {
  it("counts only the guests and marks none as the person", async () => {
    await reopen(EMPTY);
    const own = await column();

    expect(within(own).getByText("0 de 3 firmas")).toBeInTheDocument();
    expect(within(own).getAllByRole("listitem")).toHaveLength(3);
    expect(own).not.toHaveTextContent("(tú)");
  });

  it.each([
    ["from the list", EMPTY],
    ["from the list with one person left", ONE_LEFT],
  ])("asks nothing and offers no signing, opened %s", async (_how, round) => {
    await reopen(round);

    expect(await column()).toBeVisible();
    expectNothingToSign();
  });

  it("asks nothing and offers no signing when the own message is pasted", async () => {
    const { user } = start(ONE_LEFT);

    await openShared(user);

    expect(await signatures()).toBeVisible();
    expectNothingToSign();
  });

  it("is known by what the backend says, even if the list does not have it", async () => {
    const { user } = start(ONE_LEFT, { list: async () => [] });

    await openShared(user);

    expect(await copy()).toBeInTheDocument();
    expect(await signatures()).toBeVisible();
    expectNothingToSign();
  });

  it("says there are no signatures when the document has none", async () => {
    await reopen(EMPTY);

    expect(await noSignatures()).toBeVisible();
  });

  it("keeps the message, the mail and stopping, with copying first while nobody has signed", async () => {
    const { user } = await reopen(EMPTY);

    expect(await copy()).toHaveClass("rf-btn--primary");
    expect(within(await column()).getByRole("button", { name: MAIL })).toBeInTheDocument();
    await user.click(within(await column()).getByRole("button", { name: "Más acciones" }));
    expect(screen.getByRole("menuitem", { name: STOP })).toBeInTheDocument();
  });

  it("no longer puts copying first once someone has signed", async () => {
    await reopen({ ...EMPTY, signers: guestsIn(["signed"]) });

    expect(await copy()).toHaveClass("rf-btn--secondary");
  });

  it("does not ask for a new link once it has expired", async () => {
    await reopen({ ...EMPTY, expired: true });

    expect(await noSignatures()).toBeVisible();
    expect(screen.queryByText(/Pide un enlace nuevo/)).not.toBeInTheDocument();
    expect(within(await column()).queryByRole("button", { name: COPY })).not.toBeInTheDocument();
  });

  it("saves the PDF once every guest has signed", async () => {
    const save = vi.fn(async () => null);
    const { user } = await reopen(FULL, { save });

    await user.click(await screen.findByRole("button", { name: SAVE }));

    await waitFor(() => expect(save).toHaveBeenCalledWith(CONTRACT.id));
  });

  it.each([
    [ONE_LEFT, "Falta una firma"],
    [EMPTY, "Faltan 3 firmas"],
  ])("says in its row how many signatures are missing", async (round, status) => {
    start(round);

    expect(await row()).toHaveTextContent(status);
  });
});
