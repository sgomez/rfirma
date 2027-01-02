import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { inMemoryRounds, type RoundsBackend } from "./rounds/round";
import { aRememberedRound } from "./rounds/testing/remembered";
import { inMemoryWindowClosing } from "./shell/windowClosing";
import {
  inMemoryMassSigning,
  type MassSigningProgress,
  type MassSigningReport,
  reportOf,
  signedOutcome,
  unsignedOutcome,
} from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { aCertificate, document, pdfsOf, renderApp } from "./testing/harness";

type User = ReturnType<typeof userEvent.setup>;

const first = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos", pages: 4 });
const second = aMassSigningRow("Contrato-002.pdf", { folder: "Contratos", pages: 5 });
const third = aMassSigningRow("Contrato-003.pdf", { folder: "Contratos", pages: 1 });
const PAGES = { "Contrato-001.pdf": 4, "Contrato-002.pdf": 5, "Contrato-003.pdf": 1 };

function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

/** Una firma que se queda en el aire hasta que la prueba la termina, con el avance a mano. */
function aHeldSigning() {
  const gate = deferred<MassSigningReport>();
  let emit: (progress: MassSigningProgress) => void = () => {};
  return {
    sign: (_order: unknown, progress: (one: MassSigningProgress) => void) => {
      emit = progress;
      return gate.promise;
    },
    emit: (progress: MassSigningProgress) => act(() => emit(progress)),
    finish: (report: MassSigningReport) => act(async () => gate.resolve(report)),
  };
}

async function startSigning(
  user: User,
  held = aHeldSigning(),
  extra = {},
  rounds = inMemoryRounds(),
) {
  const massSigning = inMemoryMassSigning({
    files: [first, second, third],
    sign: held.sign,
    ...extra,
  });
  const windowClosing = inMemoryWindowClosing();
  const { drops } = renderApp({
    massSigning,
    windowClosing,
    rounds,
    pdfs: pdfsOf({ ...PAGES, "suelto.pdf": 2 }),
    certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
  });
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Carpeta…" }));
  await screen.findByRole("tab", { name: "3 documentos" });
  await user.click(await screen.findByRole("button", { name: "Firmar 3 documentos" }));
  return { massSigning, windowClosing, held, drops };
}

function row(name: string) {
  return screen.getByRole("row", { name: new RegExp(name) });
}

describe("App, firmando la Firma en lote", () => {
  it("advances row by row under a progress bar with Detener, without a dialog or veil", async () => {
    const user = userEvent.setup();
    const { massSigning, held } = await startSigning(user);

    expect(await screen.findByText("Firmando 1 de 3")).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Firma en lote" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Detener" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(within(row("Contrato-001")).getByText("Firmando…")).toBeInTheDocument();
    expect(within(row("Contrato-002")).getByText("En espera")).toBeInTheDocument();
    expect(massSigning.signed).toHaveLength(1);

    await held.emit({ position: 1, total: 3, outcome: signedOutcome(first.id, first.name) });

    expect(screen.getByText("Firmando 2 de 3")).toBeInTheDocument();
    expect(within(row("Contrato-001")).getByText("Firmado")).toBeInTheDocument();
    expect(within(row("Contrato-002")).getByText("Firmando…")).toBeInTheDocument();
  });

  it("signs in the order of the backend, not in the order of the tree", async () => {
    const user = userEvent.setup();
    const loose = aMassSigningRow("Índice.pdf", { folder: "Contratos", pages: 1 });
    const nested = aMassSigningRow("Recibo.pdf", { folder: "Contratos/enero", pages: 1 });
    renderApp({
      massSigning: inMemoryMassSigning({ folder: [loose, nested], sign: aHeldSigning().sign }),
      pdfs: pdfsOf({ "Índice.pdf": 1, "Recibo.pdf": 1 }),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
    await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Carpeta…" }));

    await user.click(await screen.findByRole("button", { name: "Firmar 2 documentos" }));

    expect(await screen.findByText("Firmando 1 de 2")).toBeInTheDocument();
    expect(within(row("Índice")).getByText("Firmando…")).toBeInTheDocument();
    expect(within(row("Recibo")).getByText("En espera")).toBeInTheDocument();
  });

  it("gives the whole center to the list, without the viewer", async () => {
    const user = userEvent.setup();
    await startSigning(user);

    await screen.findByText("Firmando 1 de 3");

    expect(
      screen.getByRole("treegrid", { name: "Documentos de la firma en lote" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("document", { name: "Hoja del documento" })).not.toBeInTheDocument();
  });

  it("asks Detener of the backend once, and only once", async () => {
    const user = userEvent.setup();
    const { massSigning } = await startSigning(user);

    await user.click(await screen.findByRole("button", { name: "Detener" }));

    expect(massSigning.stops).toBe(1);
    expect(screen.getByRole("button", { name: "Detener" })).toBeDisabled();
  });

  it("stays in front with Detener when a single PDF is dropped while it signs", async () => {
    const user = userEvent.setup();
    const { drops } = await startSigning(user);
    await screen.findByText("Firmando 1 de 3");

    act(() =>
      drops.drop({
        document: document("suelto.pdf"),
        alsoEntering: [],
        failure: null,
        discarded: 0,
      }),
    );

    await screen.findByRole("tab", { name: "suelto.pdf" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
    const tab = screen.getByRole("tab", { name: "3 documentos" });
    expect(tab).toHaveAttribute("aria-selected", "true");
    expect(tab).not.toBeDisabled();
    expect(screen.getByRole("button", { name: "Detener" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "suelto.pdf" })).toBeDisabled();
  });

  it("does not offer to see a joint signing while it signs", async () => {
    const user = userEvent.setup();
    const ACTA = aRememberedRound("Acta.pdf");
    let change: Parameters<RoundsBackend["onChanged"]>[0] = () => {};
    const rounds = inMemoryRounds({
      list: async () => [ACTA],
      onChanged: (listener) => {
        change = listener;
        return () => {};
      },
    });
    const { held } = await startSigning(user, aHeldSigning(), {}, rounds);
    await screen.findByText("Firmando 1 de 3");

    act(() => change([ACTA], [{ id: ACTA.id, documentName: "Acta.pdf", name: "Luis Peña" }], []));

    expect(await screen.findByText("Luis Peña ha firmado Acta.pdf")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ver" })).not.toBeInTheDocument();
    await held.finish(reportOf([signedOutcome(first.id, first.name)]));
    expect(await screen.findByRole("button", { name: "Ver" })).toBeInTheDocument();
  });

  it("refuses to add documents while it signs, with a notice", async () => {
    const user = userEvent.setup();
    const { massSigning } = await startSigning(user);
    await screen.findByText("Firmando 1 de 3");

    act(() => massSigning.drop());

    expect(await screen.findByText(/Termina la firma en lote actual/)).toBeInTheDocument();
    expect(screen.getAllByRole("tab", { name: /documentos?$/ })).toHaveLength(1);
  });
});

const signedAll = reportOf([
  signedOutcome(first.id, first.name),
  { ...signedOutcome(second.id, second.name), withoutVisibleSignature: true },
  unsignedOutcome(third.id, "documentUnreadable"),
]);

const everythingVisible = reportOf([
  signedOutcome(first.id, first.name),
  signedOutcome(second.id, second.name),
  signedOutcome(third.id, third.name),
]);

const twoLeft = reportOf([
  signedOutcome(first.id, first.name),
  unsignedOutcome(second.id, "documentUnreadable"),
  unsignedOutcome(third.id, "documentUnreadable"),
]);

const stoppedAfterFirst = reportOf(
  [
    signedOutcome(first.id, first.name),
    unsignedOutcome(second.id, "cancelled"),
    unsignedOutcome(third.id, "cancelled"),
  ],
  { stopped: true },
);

describe("App, la Firma en lote que no llega a empezar", () => {
  it("goes back to review with the failure when the PIN is wrong, and Volver clears it", async () => {
    const user = userEvent.setup();
    await startSigning(user, undefined, {
      sign: async () => {
        throw { situation: "incorrectPin", detail: "CKR_PIN_INCORRECT", attemptsLeft: 2 };
      },
    });

    expect(await screen.findByRole("button", { name: "Reintentar" })).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Volver" }));

    expect(screen.getByRole("button", { name: "Firmar 3 documentos" })).toBeInTheDocument();
    expect(screen.getByText("Contrato-001.pdf")).toBeInTheDocument();
  });
});

describe("App, el resultado de la Firma en lote", () => {
  async function finished(user: User, report: MassSigningReport = signedAll) {
    const started = await startSigning(user);
    await started.held.finish(report);
    return started;
  }

  it("says in three lines how it went, and offers the two exits", async () => {
    const user = userEvent.setup();
    await finished(user);

    expect(await screen.findByText("2 de 3 firmados")).toBeInTheDocument();
    expect(screen.getByText("1 sin firmar")).toBeInTheDocument();
    expect(screen.getByText("1 sin firma visible")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Abrir la carpeta" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Firmar otros documentos" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Firmar 3 documentos" })).not.toBeInTheDocument();
  });

  it("keeps the viewer out of the result", async () => {
    const user = userEvent.setup();
    await finished(user);

    await screen.findByText("2 de 3 firmados");

    expect(
      screen.getByRole("treegrid", { name: "Documentos de la firma en lote" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("document", { name: "Hoja del documento" })).not.toBeInTheDocument();
  });

  it("opens the destination folder", async () => {
    const user = userEvent.setup();
    const { massSigning } = await finished(user);

    await user.click(await screen.findByRole("button", { name: "Abrir la carpeta" }));

    expect(massSigning.opened).toBe(1);
  });

  it("puts the failed first in their group, as Sin firmar with the reason under the name", async () => {
    const user = userEvent.setup();
    await finished(user);
    await screen.findByText("2 de 3 firmados");

    const names = screen
      .getAllByRole("row")
      .map((one) => one.textContent ?? "")
      .filter((text) => /Contrato-00/.test(text));
    expect(names[0]).toMatch(/Contrato-003/);
    expect(within(row("Contrato-003")).getByText("Sin firmar")).toBeInTheDocument();
    expect(
      within(row("Contrato-003")).getByText("No se ha podido leer el documento"),
    ).toBeInTheDocument();
    expect(within(row("Contrato-002")).getByText("Firmado sin firma visible")).toBeInTheDocument();
    expect(within(row("Contrato-002")).getByText("Solo tiene 5 páginas")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Solo con problemas" })).not.toBeInTheDocument();
  });

  it("offers Reintentar el que falta, in the singular and without a number, when one is left", async () => {
    const user = userEvent.setup();
    await finished(user);

    expect(await screen.findByRole("button", { name: "Reintentar el que falta" })).toBeVisible();
  });

  it("offers Reintentar los que faltan, in the plural and without a number, when several are left", async () => {
    const user = userEvent.setup();
    await finished(user, twoLeft);

    expect(await screen.findByRole("button", { name: "Reintentar los que faltan" })).toBeVisible();
  });

  it("does not count documents without a visible signature when there are none", async () => {
    const user = userEvent.setup();
    await finished(user, everythingVisible);

    await screen.findByText("3 de 3 firmados");
    expect(screen.queryByText(/sin firma visible/)).not.toBeInTheDocument();
  });

  it("does not offer retrying when everything was signed", async () => {
    const user = userEvent.setup();
    await finished(user, everythingVisible);

    await screen.findByText("3 de 3 firmados");
    expect(screen.queryByRole("button", { name: /Reintentar/ })).not.toBeInTheDocument();
  });

  it("goes back to review with only the unsigned marked, asking the backend once", async () => {
    const user = userEvent.setup();
    const { massSigning } = await finished(user);

    await user.click(await screen.findByRole("button", { name: "Reintentar el que falta" }));

    expect(await screen.findByRole("button", { name: "Firmar 1 documento" })).toBeInTheDocument();
    expect(massSigning.retries).toBe(1);
    expect(screen.getByRole("checkbox", { name: "Incluir Contrato-003.pdf" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" })).not.toBeChecked();
    expect(screen.getByText("Ada Lovelace Byron")).toBeInTheDocument();
  });

  it("retries what Detener left unsigned", async () => {
    const user = userEvent.setup();
    await finished(user, stoppedAfterFirst);

    await user.click(await screen.findByRole("button", { name: "Reintentar los que faltan" }));

    expect(await screen.findByRole("button", { name: "Firmar 2 documentos" })).toBeInTheDocument();
  });

  it("marks what Detener left as Sin firmar · detenida", async () => {
    const user = userEvent.setup();
    await finished(
      user,
      reportOf(
        [
          signedOutcome(first.id, first.name),
          unsignedOutcome(second.id, "cancelled"),
          unsignedOutcome(third.id, "cancelled"),
        ],
        { stopped: true },
      ),
    );

    expect(await screen.findByText("1 de 3 firmados")).toBeInTheDocument();
    expect(within(row("Contrato-002")).getByText("Sin firmar · detenida")).toBeInTheDocument();
    expect(within(row("Contrato-003")).getByText("Sin firmar · detenida")).toBeInTheDocument();
  });

  it("rejects entering again while it shows the result", async () => {
    const user = userEvent.setup();
    const { massSigning } = await finished(user);
    await screen.findByText("2 de 3 firmados");

    act(() => massSigning.drop());

    expect(await screen.findByText(/Termina la firma en lote actual/)).toBeInTheDocument();
  });

  it("empties the list with Firmar otros documentos and keeps the configuration", async () => {
    const user = userEvent.setup();
    const { massSigning } = await finished(user);

    await user.click(await screen.findByRole("button", { name: "Firmar otros documentos" }));

    expect(await screen.findByRole("tab", { name: "0 documentos" })).toBeInTheDocument();
    expect(screen.queryByText("Contrato-001.pdf")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Firmar 0 documentos" })).toBeInTheDocument();
    expect(screen.getByText("Ada Lovelace Byron")).toBeInTheDocument();
    await expect(massSigning.addDropped()).resolves.toMatchObject({ documents: [] });
  });
});

describe("App, cerrar con la Firma en lote en marcha", () => {
  it("asks before closing the tab, and goes on signing when told so", async () => {
    const user = userEvent.setup();
    const { massSigning } = await startSigning(user);

    await user.click(await screen.findByRole("button", { name: "Cerrar 3 documentos" }));

    const dialog = await screen.findByRole("dialog");
    expect(
      within(dialog).getByText("La firma en lote no ha terminado. ¿Detenerla y cerrar?"),
    ).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Seguir firmando" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(massSigning.stops).toBe(0);
    expect(screen.getByRole("tab", { name: "3 documentos" })).toBeInTheDocument();
  });

  it("stops and closes the tab when the document in hand is done", async () => {
    const user = userEvent.setup();
    const { massSigning, held } = await startSigning(user);
    await user.click(await screen.findByRole("button", { name: "Cerrar 3 documentos" }));

    await user.click(await screen.findByRole("button", { name: "Detener y cerrar" }));

    expect(massSigning.stops).toBe(1);
    expect(screen.getByRole("tab", { name: "3 documentos" })).toBeInTheDocument();
    await held.finish(reportOf([unsignedOutcome(first.id, "cancelled")], { stopped: true }));
    await waitFor(() =>
      expect(screen.queryByRole("tab", { name: /documentos?$/ })).not.toBeInTheDocument(),
    );
  });

  it("vetoes closing the window, asks, and closes it once the document in hand is done", async () => {
    const user = userEvent.setup();
    const { windowClosing, massSigning, held } = await startSigning(user);

    let vetoed = false;
    act(() => {
      vetoed = windowClosing.request();
    });

    expect(vetoed).toBe(true);
    await user.click(await screen.findByRole("button", { name: "Detener y cerrar" }));
    expect(massSigning.stops).toBe(1);
    expect(windowClosing.closed).toBe(0);
    await held.finish(reportOf([unsignedOutcome(first.id, "cancelled")], { stopped: true }));
    await waitFor(() => expect(windowClosing.closed).toBe(1));
  });

  it("does not veto closing the window when nothing is signing", async () => {
    const windowClosing = inMemoryWindowClosing();
    renderApp({ windowClosing, pdfs: pdfsOf(PAGES) });
    await screen.findAllByRole("button", { name: "Abrir PDF…" });

    expect(windowClosing.request()).toBe(false);
  });
});
