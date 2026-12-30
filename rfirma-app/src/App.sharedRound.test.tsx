import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { lastDay } from "./rounds/dates";
import {
  inMemoryRounds,
  type RememberedRound,
  type RoundSigner,
  type RoundsBackend,
  type SharedRound,
} from "./rounds/round";
import { aRememberedRound } from "./rounds/testing/remembered";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { previousSignatureOf, reportOf } from "./signing/testing/harness";
import { document, openPdf, pdfsOf, renderApp } from "./testing/harness";

const MESSAGE = "Hay que firmar «Contrato.pdf»\n\nrfirma://ronda/abc#def";
const EXPIRES_AT = new Date(2027, 0, 5, 12).getTime() / 1000;

const signer = (name: string, overrides: Partial<RoundSigner> = {}): RoundSigner => ({
  name,
  organizer: false,
  state: "pending",
  signature: null,
  ...overrides,
});

const CONTRACT: SharedRound = {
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
const DEED: SharedRound = { ...CONTRACT, id: "acta", documentName: "Acta.pdf" };

type Options = Parameters<typeof renderApp>[0];

function start(overrides: Partial<RoundsBackend> = {}, options: Options = {}) {
  const user = userEvent.setup();
  renderApp({
    rounds: inMemoryRounds({ open: async () => CONTRACT, ...overrides }),
    pdfs: pdfsOf({ "Contrato.pdf": 4, "Acta.pdf": 1, "otro.pdf": 2 }),
    ...options,
  });
  return user;
}

const dialog = () => screen.findByRole("dialog", { name: "Abrir enlace" });
const field = () => screen.findByRole("textbox", { name: "Pega el mensaje que has recibido" });

async function askForLink(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(screen.getByRole("menuitem", { name: "Enlace…" }));
  return dialog();
}

async function paste(user: UserEvent, text = MESSAGE) {
  await user.clear(await field());
  await user.click(await field());
  await user.paste(text);
}

async function openShared(user: UserEvent, name = "Contrato.pdf") {
  await askForLink(user);
  await paste(user);
  await screen.findByRole("tab", { name, selected: true });
}

const column = () => screen.findByRole("region", { name: "Quién firma" });
const failing = (situation: string) => async () => Promise.reject({ situation, detail: "x" });

describe("where a link is opened from", () => {
  it("is in the menu of the open button, after the PDF and the folder", async () => {
    const user = start();

    await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));

    const entries = within(screen.getByRole("menu")).getAllByRole("menuitem");
    expect(entries.map((entry) => entry.textContent)).toEqual([
      "PDF…Ctrl+O",
      "Carpeta…",
      "Enlace…",
    ]);
  });

  it("opens a PDF from the menu with the same dialog as the click", async () => {
    const user = start({}, { documents: [document("otro.pdf")] });

    await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
    await user.click(screen.getByRole("menuitem", { name: /^PDF…/ }));

    expect(await screen.findByRole("tab", { name: "otro.pdf" })).toBeInTheDocument();
  });

  it.each([
    ["with the welcome", true],
    ["without it", false],
  ])("is offered by the drop zone with nothing open, %s", async (_, showWelcome) => {
    const user = start({}, { settings: { showWelcome } });

    await user.click(await screen.findByRole("button", { name: "Abrir enlace…" }));

    expect(await field()).toHaveFocus();
  });

  it("is offered by the native titlebar of Linux, in the same order", async () => {
    const titlebar = inMemoryNativeTitlebar();
    start({}, { titlebar });
    expect(titlebar.latest?.openEntries).toMatchObject({
      pdf: "PDF…",
      folder: "Carpeta…",
      link: "Enlace…",
      rounds: [],
    });

    act(() => titlebar.press({ action: "openLink" }));

    expect(await dialog()).toBeInTheDocument();
  });

  it("does not open a PDF over the dialog with Ctrl+O", async () => {
    const user = start({}, { documents: [document("otro.pdf")] });
    await askForLink(user);

    await user.keyboard("{Control>}o{/Control}");

    expect(await dialog()).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "otro.pdf" })).not.toBeInTheDocument();
  });
});

describe("pasting the message", () => {
  it("opens the document as soon as it recognises the link, with no accept button", async () => {
    const open = vi.fn(async () => CONTRACT);
    const user = start({ open });
    const asking = await askForLink(user);
    expect(within(asking).getAllByRole("button")).toHaveLength(1);

    await paste(user);

    expect(await screen.findByRole("tab", { name: "Contrato.pdf", selected: true })).toBeVisible();
    expect(open).toHaveBeenCalledExactlyOnceWith(MESSAGE);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(await screen.findByText("de 4")).toBeInTheDocument();
  });

  it("says that it is opening while it waits", async () => {
    const user = start({ open: () => new Promise(() => {}) });
    await askForLink(user);

    await paste(user);

    expect(await screen.findByText("Abriendo…")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: /^Pega/ })).not.toBeInTheDocument();
  });

  it.each([
    ["roundLinkMissing", "Ahí no hay ningún enlace."],
    ["roundLinkCut", "El enlace está cortado. Copia el mensaje entero."],
    ["roundLinkGone", "Este enlace ya no funciona."],
  ])("tells %s right there, with nothing to retry", async (situation, text) => {
    const user = start({ open: failing(situation) });
    const asking = await askForLink(user);

    await paste(user);

    expect(await within(asking).findByRole("alert")).toHaveTextContent(text);
    expect(await field()).toHaveValue(MESSAGE);
    expect(within(asking).queryByRole("button", { name: "Reintentar" })).not.toBeInTheDocument();
  });

  it("retries without a connection, keeping what was pasted", async () => {
    const open = vi
      .fn<RoundsBackend["open"]>()
      .mockRejectedValueOnce({ situation: "driveUnreachable", detail: "timeout" })
      .mockResolvedValue(CONTRACT);
    const user = start({ open });
    const asking = await askForLink(user);
    await paste(user);
    expect(await within(asking).findByRole("alert")).toHaveTextContent("Sin conexión.");

    await user.click(within(asking).getByRole("button", { name: "Reintentar" }));

    expect(await screen.findByRole("tab", { name: "Contrato.pdf" })).toBeInTheDocument();
    expect(open.mock.calls).toEqual([[MESSAGE], [MESSAGE]]);
  });

  it("says nothing of an empty field", async () => {
    const user = start({ open: failing("roundLinkMissing") });
    const asking = await askForLink(user);
    await paste(user);
    await within(asking).findByRole("alert");

    await user.clear(await field());

    expect(within(asking).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("only listens to the last thing pasted", async () => {
    const answers: ((round: SharedRound) => void)[] = [];
    const user = start({ open: () => new Promise((answer) => answers.push(answer)) });
    await askForLink(user);
    const text = await field();
    fireEvent.change(text, { target: { value: "uno" } });
    fireEvent.change(text, { target: { value: "dos" } });

    await act(async () => answers[0]?.(CONTRACT));
    expect(screen.queryByRole("tab", { name: "Contrato.pdf" })).not.toBeInTheDocument();
    await act(async () => answers[1]?.(DEED));

    expect(await screen.findByRole("tab", { name: "Acta.pdf" })).toBeInTheDocument();
  });

  it("opens nothing if it is cancelled meanwhile", async () => {
    let answer: (round: SharedRound) => void = () => {};
    const user = start({
      open: () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    });
    const asking = await askForLink(user);
    await paste(user);

    await user.click(within(asking).getByRole("button", { name: "Cancelar" }));
    await act(async () => answer(CONTRACT));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Contrato.pdf" })).not.toBeInTheDocument();
  });

  it("goes back to the same tab when the same link is pasted again, with what is new", async () => {
    const everyone = CONTRACT.signers.map((each) => ({ ...each, state: "signed" as const }));
    const open = vi
      .fn<RoundsBackend["open"]>()
      .mockResolvedValueOnce(CONTRACT)
      .mockResolvedValue({ ...CONTRACT, signers: everyone });
    const pdfs = pdfsOf({ "Contrato.pdf": 4 });
    const read = vi.spyOn(pdfs, "open");
    const user = start({ open }, { pdfs });
    await openShared(user);
    await waitFor(() => expect(read).toHaveBeenCalledOnce());

    await openShared(user);

    expect(screen.getAllByRole("tab", { name: "Contrato.pdf" })).toHaveLength(1);
    expect(within(await column()).getByText("Firmado por todos")).toBeInTheDocument();
    await waitFor(() => expect(read).toHaveBeenCalledTimes(2));
  });
});

describe("the tab of a shared document", () => {
  it("says how many have signed, until when, and how each person is", async () => {
    const user = start();
    await openShared(user);

    const people = await column();
    expect(within(people).getByText("2 de 4 firmas")).toBeInTheDocument();
    expect(within(people).getByText("Hasta el 5 de enero")).toBeInTheDocument();
    const rows = within(people).getAllByRole("listitem");
    expect(rows.map((row) => row.textContent)).toEqual([
      "Marta SolerFirmado, 2 ene 2026",
      "Ana RuizSin firmar",
      "Ana FerrerFirmando…",
      "Luis PeñaFirmado, 3 ene 2026",
    ]);
  });

  it("shows the signatures of the document, and never reads it as one of the disk", async () => {
    const previousSignatures = vi.fn(async () => reportOf([]));
    const previewFor = vi.fn();
    const organizer = vi.fn(async () => "SOLER GIL MARTA");
    const { unavailableSigningBackend } = await import("./signing/flow");
    const user = start(
      { organizer },
      {
        signer: { ...unavailableSigningBackend(), previousSignatures },
        destinations: { previewFor, chooseSingle: async () => null },
      },
    );
    await openShared(user);

    const signatures = await screen.findByRole("region", { name: "Firmas del documento" });
    expect(within(signatures).getByText("PEÑA GIL LUIS")).toBeInTheDocument();
    expect(previousSignatures).not.toHaveBeenCalled();
    expect(previewFor).not.toHaveBeenCalled();
    expect(organizer).not.toHaveBeenCalled();
  });

  it("leaves no trace in the recents", async () => {
    const user = start();
    await openShared(user);

    await user.click(screen.getByRole("button", { name: "Más formas de abrir" }));

    expect(screen.queryByText("Abiertos recientemente")).not.toBeInTheDocument();
  });

  it("gives way to a PDF of the disk and comes back with its tab", async () => {
    const user = start({}, { documents: [document("otro.pdf")] });
    await openShared(user);

    await openPdf(user);
    await screen.findByRole("tab", { name: "otro.pdf", selected: true });
    expect(screen.queryByRole("region", { name: "Quién firma" })).not.toBeInTheDocument();
    expect(await screen.findByRole("region", { name: "Panel de firma" })).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));
    expect(await column()).toBeInTheDocument();
  });

  it("comes to the front of the Firma masiva", async () => {
    const user = start(
      {},
      { massSigning: inMemoryMassSigning({ folder: [aMassSigningRow("otro.pdf")] }) },
    );
    await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
    await user.click(screen.getByRole("menuitem", { name: "Carpeta…" }));
    await screen.findByRole("tab", { name: "1 documento", selected: true });

    await openShared(user);

    expect(await column()).toBeInTheDocument();
  });

  it("says that it can no longer be signed once it has expired", async () => {
    const user = start({ open: async () => ({ ...CONTRACT, expired: true }) });
    await openShared(user);

    expect(within(await column()).getByText("Caducó el 5 de enero")).toBeInTheDocument();
    const notice = await screen.findByRole("alert");
    expect(notice).toHaveTextContent("Ya no se puede firmar");
    expect(notice).toHaveTextContent("Pide un enlace nuevo.");
  });

  it("does not ask for a new link of a document everyone has signed", async () => {
    const signers = CONTRACT.signers.map((each) => ({ ...each, state: "signed" as const }));
    const user = start({ open: async () => ({ ...CONTRACT, signers, expired: true }) });
    await openShared(user);

    expect(within(await column()).getByText("Firmado por todos")).toBeInTheDocument();
    expect(screen.queryByText("Ya no se puede firmar")).not.toBeInTheDocument();
  });

  it.each<[RememberedRound["status"], string]>([
    ["noLongerShared", "Ya no se comparte"],
    ["expired", `Caducó el ${lastDay(EXPIRES_AT, "es")}`],
  ])("learns while it is open that it is %s, and nothing else changes it", async (status, text) => {
    const listeners: Parameters<RoundsBackend["onChanged"]>[0][] = [];
    const user = start({
      onChanged: (listener) => {
        listeners.push(listener);
        return () => {};
      },
    });
    await openShared(user);
    const tell = (rounds: readonly RememberedRound[]) =>
      act(() => {
        for (const listener of listeners) listener(rounds, []);
      });

    tell([
      aRememberedRound("Acta.pdf", { id: "acta", status }),
      aRememberedRound("Contrato.pdf", { id: "contrato", status: "awaitsYou" }),
    ]);
    expect(within(await column()).getByText("Hasta el 5 de enero")).toBeInTheDocument();

    tell([aRememberedRound("Contrato.pdf", { id: "contrato", status })]);
    expect(within(await column()).getByText(text)).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Ya no se puede firmar");
  });
});
