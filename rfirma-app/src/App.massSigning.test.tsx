import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { PageSet } from "./placement/pageSets";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { inMemoryMassSigning, type MassSigningRow } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { aCertificate, document, openPdf, pdfsOf, renderApp } from "./testing/harness";

type User = ReturnType<typeof userEvent.setup>;

const first = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero", pages: 4 });
const second = aMassSigningRow("Contrato-002.pdf", { folder: "Contratos/enero", pages: 5 });
const annex = aMassSigningRow("Anexo-002.pdf", { folder: "Contratos/enero", pages: 1 });
const PAGES = { "Contrato-001.pdf": 4, "Contrato-002.pdf": 5, "Anexo-002.pdf": 1 };

async function enterMassSigning(user: User, gesture: "Abrir carpeta…") {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: gesture }));
}

function documentsTable() {
  return screen.getByRole("table", { name: "Documentos de la Firma masiva" });
}

// Grada A: la pestaña de la Firma masiva, sobre la aplicación entera con sus puertos doblados.
describe("App, la entrada de la Firma masiva", () => {
  it("opens the Firma masiva tab from Abrir carpeta… in the arrow of the open button", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second] }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    expect(
      await screen.findByRole("tab", { name: "2 documentos", selected: true }),
    ).toBeInTheDocument();
    expect(within(documentsTable()).getByText("Contrato-002.pdf")).toBeInTheDocument();
  });

  it("opens the Firma masiva tab from Abrir carpeta…", async () => {
    const user = userEvent.setup();
    renderApp({ massSigning: inMemoryMassSigning({ folder: [first] }), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Abrir carpeta…");

    expect(await screen.findByRole("tab", { name: "1 documento" })).toBeInTheDocument();
  });

  it("opens no tab when the dialog is closed without choosing", async () => {
    const user = userEvent.setup();
    renderApp({ massSigning: inMemoryMassSigning(), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Abrir carpeta…");

    await act(async () => {});
    expect(screen.queryByRole("tab", { name: /documentos?$/ })).not.toBeInTheDocument();
  });

  it("opens the Firma masiva when several files or a folder are dropped on the window", async () => {
    const massSigning = inMemoryMassSigning({ dropped: [first, second, annex] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await screen.findAllByRole("button", { name: "Abrir PDF…" });

    act(() => massSigning.drop());

    expect(await screen.findByRole("tab", { name: "3 documentos" })).toBeInTheDocument();
  });

  it("adds to the same tab when entering again while reviewing", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ files: [first], dropped: [second, annex] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento" });

    act(() => massSigning.drop());

    expect(await screen.findByRole("tab", { name: "3 documentos" })).toBeInTheDocument();
    expect(screen.getAllByRole("tab", { name: /documentos?$/ })).toHaveLength(1);
  });

  it("enters from the native titlebar", async () => {
    const titlebar = inMemoryNativeTitlebar();
    renderApp({
      titlebar,
      massSigning: inMemoryMassSigning({ folder: [first] }),
      pdfs: pdfsOf(PAGES),
    });
    await waitFor(() => expect(titlebar.latest?.labels.massSigningFolder).toBe("Abrir carpeta…"));

    act(() => titlebar.press({ action: "massSigningFolder" }));

    expect(await screen.findByRole("tab", { name: "1 documento" })).toBeInTheDocument();
  });

  it("keeps the open documents out of the batch and goes back to them by their tab", async () => {
    const user = userEvent.setup();
    renderApp({
      documents: [document("memoria.pdf")],
      massSigning: inMemoryMassSigning({ files: [first] }),
      pdfs: pdfsOf({ ...PAGES, "memoria.pdf": 3 }),
    });
    await openPdf(user);
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento", selected: true });
    expect(within(documentsTable()).queryByText("memoria.pdf")).not.toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "memoria.pdf" }));

    expect(
      await screen.findByRole("tab", { name: "memoria.pdf", selected: true }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("table", { name: "Documentos de la Firma masiva" })).toBeNull();
  });

  it("brings back the document in front before it with its current placement", async () => {
    const user = userEvent.setup();
    renderApp({
      documents: [document("memoria.pdf")],
      massSigning: inMemoryMassSigning({ files: [first] }),
      pdfs: pdfsOf({ ...PAGES, "memoria.pdf": 3 }),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await openPdf(user);
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await user.click(await screen.findByRole("switch", { name: "Firma visible" }));
    await user.click(await screen.findByRole("radio", { name: "Todas" }));
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento", selected: true });

    await user.click(screen.getByRole("tab", { name: "memoria.pdf" }));

    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    expect(await screen.findByRole("radio", { name: "Todas" })).toBeChecked();
  });

  it("brings back the document in front before it when it is opened again", async () => {
    const user = userEvent.setup();
    renderApp({
      documents: [document("memoria.pdf"), document("memoria.pdf")],
      massSigning: inMemoryMassSigning({ files: [first] }),
      pdfs: pdfsOf({ ...PAGES, "memoria.pdf": 3 }),
    });
    await openPdf(user);
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento", selected: true });

    await openPdf(user);

    expect(
      await screen.findByRole("tab", { name: "memoria.pdf", selected: true }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("table", { name: "Documentos de la Firma masiva" })).toBeNull();
  });

  it("stays in front when the tab of the document in front before it is closed", async () => {
    const user = userEvent.setup();
    renderApp({
      documents: [document("memoria.pdf"), document("otro.pdf")],
      massSigning: inMemoryMassSigning({ files: [first] }),
      pdfs: pdfsOf({ ...PAGES, "memoria.pdf": 3, "otro.pdf": 2 }),
    });
    await openPdf(user);
    await openPdf(user);
    await screen.findByRole("tab", { name: "otro.pdf", selected: true });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento", selected: true });

    await user.click(screen.getByRole("button", { name: "Cerrar otro.pdf" }));

    await waitFor(() =>
      expect(screen.queryByRole("tab", { name: "otro.pdf" })).not.toBeInTheDocument(),
    );
    expect(screen.getByRole("tab", { name: "1 documento", selected: true })).toBeInTheDocument();
    expect(documentsTable()).toBeInTheDocument();
  });

  it("closes its tab and empties the list", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ files: [first] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento" });

    await user.click(screen.getByRole("button", { name: "Cerrar 1 documento" }));

    await waitFor(() =>
      expect(screen.queryByRole("tab", { name: /documentos?$/ })).not.toBeInTheDocument(),
    );
    await expect(massSigning.addDropped()).resolves.toMatchObject({ documents: [] });
  });
});

const encrypted = {
  situation: "documentEncrypted",
  detail: "cifrado",
  attemptsLeft: null,
} as const;

function viewer() {
  return screen.getByRole("region", { name: "Visor del documento" });
}

function rowOf(name: string) {
  return within(documentsTable()).getByRole("row", { name: new RegExp(name) });
}

function beyondItsPages(row: MassSigningRow, pages: PageSet | null) {
  if (pages === null || pages === "all" || !("only" in pages)) return false;
  return pages.only.some((page) => page > (row.pages ?? 0));
}

async function typeThesePages(user: User, text: string) {
  const panel = await screen.findByRole("region", { name: "Panel de firma" });
  await user.click(await within(panel).findByRole("switch", { name: "Firma visible" }));
  await user.click(await within(panel).findByRole("radio", { name: "Varias" }));
  const field = within(panel).getByRole("textbox", { name: "Páginas de la firma visible" });
  await user.clear(field);
  await user.type(field, text);
  return panel;
}

describe("App, la lista de la Firma masiva", () => {
  it("says the state of each row in a word, without notices or columns", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({
      files: [
        aMassSigningRow("Cifrado.pdf", { refusal: encrypted }),
        aMassSigningRow("Normal.pdf"),
        aMassSigningRow("Firmado.pdf", { previousSignatures: true }),
        aMassSigningRow("Corto.pdf", { pages: 1, pagesUnresolved: true }),
      ],
      skipped: 2,
    });
    renderApp({ massSigning, pdfs: pdfsOf({ "Normal.pdf": 4, "Firmado.pdf": 4, "Corto.pdf": 1 }) });

    await enterMassSigning(user, "Abrir carpeta…");

    await screen.findByRole("tab", { name: "4 documentos" });
    const rows = within(documentsTable()).getAllByRole("row");
    expect(rows.map((row) => row.textContent)).toEqual([
      "Normal.pdf",
      "Firmado.pdfYa firmado",
      "Corto.pdfSolo tiene 1 página",
      "Cifrado.pdfTiene contraseña",
    ]);
    expect(within(documentsTable()).queryByRole("columnheader")).not.toBeInTheDocument();
    expect(screen.queryByText(/saltado/)).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("groups the rows by the subfolder of the folder that entered, the refused at the end", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [
          aMassSigningRow("Cifrado.pdf", { folder: "Contratos/enero", refusal: encrypted }),
          aMassSigningRow("Contrato-004.pdf", { folder: "Contratos/febrero" }),
          aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" }),
          aMassSigningRow("Índice.pdf", { folder: "Contratos" }),
        ],
      }),
      pdfs: pdfsOf({ "Contrato-001.pdf": 4, "Contrato-004.pdf": 4, "Índice.pdf": 1 }),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const january = await screen.findByRole("rowgroup", { name: "enero" });
    expect(
      within(january)
        .getAllByRole("row")
        .map((row) => row.textContent),
    ).toEqual(["enero1", "Contrato-001.pdf", "Cifrado.pdfTiene contraseña"]);
    expect(screen.getByRole("rowgroup", { name: "febrero" })).toHaveTextContent("Contrato-004.pdf");
    expect(screen.getByRole("rowgroup", { name: "Contratos" })).toHaveTextContent("Índice.pdf");
    expect(within(rowOf("Cifrado")).getByRole("button", { name: "Cifrado.pdf" })).toBeDisabled();
  });

  it("is flat when there is no folder to group by", async () => {
    const user = userEvent.setup();
    const loose = [aMassSigningRow("Contrato-001.pdf"), aMassSigningRow("Contrato-002.pdf")];
    renderApp({ massSigning: inMemoryMassSigning({ files: loose }), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Abrir carpeta…");

    await screen.findByRole("tab", { name: "2 documentos" });
    expect(within(documentsTable()).getAllByRole("row")).toHaveLength(2);
    expect(screen.queryByRole("rowgroup", { name: /./ })).not.toBeInTheDocument();
  });

  it("adds more documents with Añadir…", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [second], folder: [first] }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento" });

    await user.click(screen.getByRole("button", { name: "Añadir…" }));
    await user.click(screen.getByRole("menuitem", { name: "Ficheros…" }));

    expect(await screen.findByRole("tab", { name: "2 documentos" })).toBeInTheDocument();
  });

  it("says where the batch is saved: beside each original", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [first, second],
        destination: {
          folder: "Documentos",
          refusal: null,
          besideTheOriginals: 2,
          folderEntered: true,
        },
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Junto a cada original")).toBeInTheDocument();
    expect(within(panel).getByText("<nombre>-firmado.pdf")).toBeInTheDocument();
  });

  it("says where the batch is saved: the destination folder", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [first],
        destination: {
          folder: "Firmados",
          refusal: null,
          besideTheOriginals: 0,
          folderEntered: true,
        },
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Firmados")).toBeInTheDocument();
    expect(within(panel).getByText("<carpeta>/<nombre>-firmado.pdf")).toBeInTheDocument();
  });

  it("says the loose files fall in the destination folder without a subfolder", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [first],
        destination: {
          folder: "Firmados",
          refusal: null,
          besideTheOriginals: 0,
          folderEntered: false,
        },
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Firmados")).toBeInTheDocument();
    expect(within(panel).getByText("<nombre>-firmado.pdf")).toBeInTheDocument();
  });

  it("changes the output folder of this batch with Cambiar", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({
      folder: [first],
      destination: {
        folder: "Documentos",
        refusal: null,
        besideTheOriginals: 1,
        folderEntered: true,
      },
      chosenDestination: {
        folder: "Salida",
        refusal: null,
        besideTheOriginals: 0,
        folderEntered: true,
      },
    });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await enterMassSigning(user, "Abrir carpeta…");
    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Junto a cada original")).toBeInTheDocument();

    await user.click(within(panel).getByRole("button", { name: "Cambiar" }));

    expect(await within(panel).findByText("Salida")).toBeInTheDocument();
    expect(within(panel).getByText("<carpeta>/<nombre>-firmado.pdf")).toBeInTheDocument();
    expect(massSigning.destinationChoices).toBe(1);
  });

  it("leaves the destination as it was when the folder dialog is closed", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [first],
        destination: {
          folder: "Documentos",
          refusal: null,
          besideTheOriginals: 1,
          folderEntered: true,
        },
      }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Abrir carpeta…");
    const panel = await screen.findByRole("region", { name: "Panel de firma" });

    await user.click(await within(panel).findByRole("button", { name: "Cambiar" }));

    expect(within(panel).getByText("Junto a cada original")).toBeInTheDocument();
  });
});

describe("App, la vista única de la Firma masiva", () => {
  it("shows the list and the document of the chosen row at once, without tabs nor a choice", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second, annex] }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    expect(await within(viewer()).findByText("de 4")).toBeInTheDocument();
    expect(documentsTable()).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Plantilla" })).not.toBeInTheDocument();
    expect(
      screen.queryByRole("combobox", { name: "Documento de la plantilla" }),
    ).not.toBeInTheDocument();

    await user.click(within(documentsTable()).getByRole("button", { name: "Contrato-002.pdf" }));

    expect(await within(viewer()).findByText("de 5")).toBeInTheDocument();
    expect(rowOf("Contrato-002")).toHaveAttribute("aria-current", "true");
  });

  it("goes through the rows with the up and down arrows", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second, annex] }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Abrir carpeta…");
    await within(viewer()).findByText("de 4");
    within(documentsTable()).getByRole("button", { name: "Contrato-001.pdf" }).focus();

    await user.keyboard("{ArrowDown}");
    expect(await within(viewer()).findByText("de 5")).toBeInTheDocument();
    expect(
      within(documentsTable()).getByRole("button", { name: "Contrato-002.pdf" }),
    ).toHaveFocus();

    await user.keyboard("{ArrowDown}");
    expect(await within(viewer()).findByText("de 1")).toBeInTheDocument();

    await user.keyboard("{ArrowUp}");
    expect(await within(viewer()).findByText("de 5")).toBeInTheDocument();
  });

  it("chooses the first admitted row as it is listed when entering", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [
          aMassSigningRow("Cifrado.pdf", { folder: "Contratos/enero", refusal: encrypted }),
          { ...second, folder: "Contratos/febrero" },
          first,
        ],
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    expect(await within(viewer()).findByText("de 4")).toBeInTheDocument();
    expect(rowOf("Contrato-001")).toHaveAttribute("aria-current", "true");
  });

  it("keeps the placement after visiting another tab and coming back", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ files: [first] });
    renderApp({
      documents: [document("memoria.pdf")],
      massSigning,
      pdfs: pdfsOf({ ...PAGES, "memoria.pdf": 3 }),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await openPdf(user);
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("tab", { name: "1 documento", selected: true });
    await user.click(await screen.findByRole("switch", { name: "Firma visible" }));
    await user.click(await screen.findByRole("radio", { name: "Todas" }));

    await user.click(screen.getByRole("tab", { name: "memoria.pdf" }));
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await user.click(screen.getByRole("tab", { name: "1 documento" }));
    await screen.findByRole("tab", { name: "1 documento", selected: true });
    await user.click(await screen.findByRole("button", { name: /^Firmar \d+ documentos?$/ }));

    await waitFor(() => expect(massSigning.signed).toHaveLength(1));
    expect(massSigning.signed[0]?.placement?.pages).toBe("all");
  });
});

describe("App, las páginas de la firma visible con varios documentos", () => {
  function render() {
    const massSigning = inMemoryMassSigning({
      files: [first, annex],
      unresolved: beyondItsPages,
    });
    renderApp({
      massSigning,
      pdfs: pdfsOf(PAGES),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    return massSigning;
  }

  it("checks the field against the longest document, not the one in view", async () => {
    const user = userEvent.setup();
    const massSigning = render();
    await enterMassSigning(user, "Abrir carpeta…");
    await user.click(
      await within(documentsTable()).findByRole("button", { name: "Anexo-002.pdf" }),
    );
    await within(viewer()).findByText("de 1");

    const panel = await typeThesePages(user, "1, 2");

    expect(within(panel).queryByText("Solo hay 1 página")).not.toBeInTheDocument();
    await waitFor(() => expect(massSigning.reviewed.at(-1)).toEqual({ only: [1, 2] }));
    expect(await within(rowOf("Anexo-002")).findByText("Solo tiene 1 página")).toBeInTheDocument();
  });

  it("draws no box on the document in view where it does not fit", async () => {
    const user = userEvent.setup();
    render();
    await enterMassSigning(user, "Abrir carpeta…");
    await typeThesePages(user, "1, 2");
    await screen.findByRole("application", { name: "Recuadro de la firma visible" });

    await user.click(within(documentsTable()).getByRole("button", { name: "Anexo-002.pdf" }));

    await within(viewer()).findByText("de 1");
    await within(rowOf("Anexo-002")).findByText("Solo tiene 1 página");
    expect(
      screen.queryByRole("application", { name: "Recuadro de la firma visible" }),
    ).not.toBeInTheDocument();
  });

  it("marks no row as short of pages while the field has an error", async () => {
    const user = userEvent.setup();
    render();
    await enterMassSigning(user, "Abrir carpeta…");
    await typeThesePages(user, "1, 2");
    await within(rowOf("Anexo-002")).findByText("Solo tiene 1 página");

    await user.type(screen.getByRole("textbox", { name: "Páginas de la firma visible" }), ", 5-3");

    expect(await screen.findByText(/va al revés/)).toBeInTheDocument();
    expect(within(rowOf("Anexo-002")).queryByText("Solo tiene 1 página")).not.toBeInTheDocument();
  });

  it("echoes «Varias» as with a single document, in numbers of the document in front", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second] }),
      pdfs: pdfsOf(PAGES),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await enterMassSigning(user, "Abrir carpeta…");
    await user.click(await screen.findByRole("switch", { name: "Firma visible" }));
    await user.click(await screen.findByRole("radio", { name: "Varias" }));
    const field = screen.getByRole("textbox", { name: "Páginas de la firma visible" });

    await user.clear(field);
    await user.type(field, "-1");
    expect(await screen.findByText("La última página")).toBeInTheDocument();

    await user.clear(field);
    await user.type(field, "-2");
    expect(await screen.findByText("En este documento, la página 3")).toBeInTheDocument();
    expect(screen.queryByText(/plantilla/)).not.toBeInTheDocument();
  });
});

describe("App, las casillas de la Firma masiva", () => {
  const january1 = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos 2026/enero" });
  const january2 = aMassSigningRow("Contrato-002.pdf", { folder: "Contratos 2026/enero" });
  const february = aMassSigningRow("Contrato-004.pdf", { folder: "Contratos 2026/febrero" });
  const PAGES_4 = { "Contrato-001.pdf": 4, "Contrato-002.pdf": 4, "Contrato-004.pdf": 4 };

  async function enterFolder() {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ folder: [january1, january2, february] });
    renderApp({
      massSigning,
      pdfs: pdfsOf(PAGES_4),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await enterMassSigning(user, "Abrir carpeta…");
    await screen.findByRole("table", { name: "Documentos de la Firma masiva" });
    return { user, massSigning };
  }

  it("names the folder and how many are marked in the header, with Añadir…", async () => {
    await enterFolder();

    const head = screen.getByRole("region", { name: "Documentos" });
    expect(within(head).getByText("Contratos 2026 · 3")).toBeInTheDocument();
    expect(within(head).getByRole("button", { name: "Añadir…" })).toBeInTheDocument();
  });

  it("says the count of loose files in the header, with plural", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [aMassSigningRow("Contrato-001.pdf"), aMassSigningRow("Contrato-002.pdf")],
      }),
      pdfs: pdfsOf(PAGES_4),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const [, header] = await screen.findAllByText("2 documentos");
    expect(header).toBeInTheDocument();
  });

  it("starts with everything marked and a button that says how many are signed", async () => {
    await enterFolder();

    expect(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Firmar 3 documentos" })).toBeEnabled();
    expect(within(rowGroup("enero")).getByText("2")).toBeInTheDocument();
  });

  it("leaves a document out with its checkbox and registers it in the backend", async () => {
    const { user, massSigning } = await enterFolder();

    await user.click(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" }));

    expect(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" })).not.toBeChecked();
    expect(await screen.findByRole("button", { name: "Firmar 2 documentos" })).toBeInTheDocument();
    expect(screen.getByText("Contratos 2026 · 2")).toBeInTheDocument();
    expect(massSigning.marks).toEqual([{ ids: [january1.id], included: false }]);
  });

  it("marks and unmarks the whole group with the checkbox of its subfolder", async () => {
    const { user, massSigning } = await enterFolder();
    const box = screen.getByRole("checkbox", { name: "Incluir enero" });

    await user.click(box);

    expect(massSigning.marks).toEqual([{ ids: [january1.id, january2.id], included: false }]);
    expect(await screen.findByRole("button", { name: "Firmar 1 documento" })).toBeInTheDocument();
    expect(within(rowGroup("enero")).getByText("0 de 2")).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Incluir enero" })).not.toBeChecked();

    await user.click(screen.getByRole("checkbox", { name: "Incluir enero" }));

    expect(await screen.findByRole("button", { name: "Firmar 3 documentos" })).toBeInTheDocument();
  });

  it("leaves the checkbox of a subfolder half way when only some of its documents are marked", async () => {
    const { user } = await enterFolder();

    await user.click(screen.getByRole("checkbox", { name: "Incluir Contrato-002.pdf" }));

    await waitFor(() =>
      expect(screen.getByRole("checkbox", { name: "Incluir enero" })).toBePartiallyChecked(),
    );
    expect(within(rowGroup("enero")).getByText("1 de 2")).toBeInTheDocument();
  });

  it("disables the button with none marked", async () => {
    const { user } = await enterFolder();

    await user.click(screen.getByRole("checkbox", { name: "Incluir enero" }));
    await user.click(screen.getByRole("checkbox", { name: "Incluir febrero" }));

    const button = await screen.findByRole("button", { name: "Firmar 0 documentos" });
    expect(button).toBeDisabled();
  });

  it("disables the checkbox of a refused document, which is never marked", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [aMassSigningRow("Cifrado.pdf", { refusal: encrypted, included: false })],
      }),
      pdfs: pdfsOf(PAGES_4),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    const box = await screen.findByRole("checkbox", { name: "Incluir Cifrado.pdf" });
    expect(box).toBeDisabled();
    expect(box).not.toBeChecked();
  });

  it("signs only what is marked and shows no checkboxes while it signs", async () => {
    const { user, massSigning } = await enterFolder();
    await user.click(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" }));
    await user.click(await screen.findByRole("button", { name: "Firmar 2 documentos" }));

    await screen.findByText("2 de 2 firmados");

    expect(massSigning.signedIds).toEqual([january2.id, february.id]);
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  });
});

function rowGroup(name: string) {
  return screen.getByRole("rowgroup", { name });
}
