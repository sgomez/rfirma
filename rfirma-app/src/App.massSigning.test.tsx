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
  return screen.getByRole("treegrid", { name: "Documentos de la Firma masiva" });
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
    expect(screen.queryByRole("treegrid", { name: "Documentos de la Firma masiva" })).toBeNull();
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
    expect(screen.queryByRole("treegrid", { name: "Documentos de la Firma masiva" })).toBeNull();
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
  it("names the state of each row with an icon, without notices or columns", async () => {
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

    await screen.findByRole("tab", { name: "3 documentos" });
    const rows = within(documentsTable()).getAllByRole("row");
    expect(rows.map((row) => row.textContent)).toEqual([
      "Normal.pdf",
      "Firmado.pdf",
      "Corto.pdf",
      "Cifrado.pdf",
    ]);
    expect(within(rowOf("Normal")).queryByRole("img")).not.toBeInTheDocument();
    expect(within(rowOf("Firmado")).getByRole("img", { name: "Ya firmado" })).toBeInTheDocument();
    expect(
      within(rowOf("Corto")).getByRole("img", { name: "Solo tiene 1 página" }),
    ).toBeInTheDocument();
    expect(
      within(rowOf("Cifrado")).getByRole("img", { name: "Tiene contraseña" }),
    ).toBeInTheDocument();
    expect(within(documentsTable()).queryByRole("columnheader")).not.toBeInTheDocument();
    expect(screen.queryByText(/saltado/)).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("nests the subfolders of the folder that entered before its documents, the refused at the end", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [
          aMassSigningRow("Índice.pdf", { folder: "Contratos" }),
          aMassSigningRow("Cifrado.pdf", { folder: "Contratos/enero", refusal: encrypted }),
          aMassSigningRow("Contrato-004.pdf", { folder: "Contratos/febrero" }),
          aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" }),
          aMassSigningRow("Recibo.pdf", { folder: "Contratos/enero/recibos" }),
        ],
      }),
      pdfs: pdfsOf({
        "Contrato-001.pdf": 4,
        "Contrato-004.pdf": 4,
        "Índice.pdf": 1,
        "Recibo.pdf": 1,
      }),
    });

    await enterMassSigning(user, "Abrir carpeta…");

    await screen.findByRole("row", { name: "enero" });
    const rows = within(documentsTable()).getAllByRole("row");
    expect(
      rows.map((row) => [row.getAttribute("aria-label"), row.getAttribute("aria-level")]),
    ).toEqual([
      ["enero", "1"],
      ["recibos", "2"],
      ["Recibo.pdf", "3"],
      ["Contrato-001.pdf", "2"],
      ["Cifrado.pdf", "2"],
      ["febrero", "1"],
      ["Contrato-004.pdf", "2"],
      ["Índice.pdf", "1"],
    ]);
    await user.click(rowOf("Cifrado"));
    expect(rowOf("Cifrado")).not.toHaveAttribute("aria-selected", "true");
  });

  it("folds a subfolder and unfolds it again", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        folder: [aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" })],
      }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Abrir carpeta…");

    await user.click(await screen.findByRole("row", { name: "enero" }));

    expect(screen.getByRole("row", { name: "enero" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("row", { name: "Contrato-001.pdf" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("row", { name: "enero" }));

    expect(screen.getByRole("row", { name: "Contrato-001.pdf" })).toBeInTheDocument();
  });

  it("unfolds the subfolders of a folder added later", async () => {
    const massSigning = inMemoryMassSigning({
      dropped: [aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" })],
      folder: [aMassSigningRow("Contrato-004.pdf", { folder: "Contratos/febrero" })],
    });
    const user = userEvent.setup();
    renderApp({ massSigning, pdfs: pdfsOf({ "Contrato-001.pdf": 4, "Contrato-004.pdf": 4 }) });
    await screen.findAllByRole("button", { name: "Abrir PDF…" });
    act(() => massSigning.drop());
    await screen.findByRole("row", { name: "enero" });

    await user.click(screen.getByRole("button", { name: "Añadir…" }));
    await user.click(screen.getByRole("menuitem", { name: "Abrir carpeta…" }));

    expect(await screen.findByRole("row", { name: "febrero" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    expect(screen.getByRole("row", { name: "Contrato-004.pdf" })).toBeInTheDocument();
  });

  it("keeps apart two folders that entered with subfolders of the same name", async () => {
    const massSigning = inMemoryMassSigning({
      dropped: [
        aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" }),
        aMassSigningRow("Índice.pdf", { folder: "Contratos" }),
      ],
      folder: [aMassSigningRow("Factura-001.pdf", { folder: "Facturas/enero" })],
    });
    const user = userEvent.setup();
    renderApp({
      massSigning,
      pdfs: pdfsOf({ "Contrato-001.pdf": 4, "Índice.pdf": 1, "Factura-001.pdf": 1 }),
    });
    await screen.findAllByRole("button", { name: "Abrir PDF…" });
    act(() => massSigning.drop());
    await screen.findByRole("row", { name: "enero" });

    await user.click(screen.getByRole("button", { name: "Añadir…" }));
    await user.click(screen.getByRole("menuitem", { name: "Abrir carpeta…" }));

    await screen.findByRole("row", { name: "Facturas" });
    const rows = within(documentsTable()).getAllByRole("row");
    expect(
      rows.map((row) => [row.getAttribute("aria-label"), row.getAttribute("aria-level")]),
    ).toEqual([
      ["Contratos", "1"],
      ["enero", "2"],
      ["Contrato-001.pdf", "3"],
      ["Índice.pdf", "2"],
      ["Facturas", "1"],
      ["enero", "2"],
      ["Factura-001.pdf", "3"],
    ]);
  });

  it("is flat when there is no folder to group by", async () => {
    const user = userEvent.setup();
    const loose = [aMassSigningRow("Contrato-001.pdf"), aMassSigningRow("Contrato-002.pdf")];
    renderApp({ massSigning: inMemoryMassSigning({ files: loose }), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Abrir carpeta…");

    await screen.findByRole("tab", { name: "2 documentos" });
    const rows = within(documentsTable()).getAllByRole("row");
    expect(rows.map((row) => row.getAttribute("aria-level"))).toEqual(["1", "1"]);
    expect(rows.some((row) => row.hasAttribute("aria-expanded"))).toBe(false);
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

    await user.click(within(documentsTable()).getByRole("row", { name: "Contrato-002.pdf" }));

    expect(await within(viewer()).findByText("de 5")).toBeInTheDocument();
    expect(rowOf("Contrato-002")).toHaveAttribute("aria-selected", "true");
  });

  it("goes through the rows with the up and down arrows", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second, annex] }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Abrir carpeta…");
    await within(viewer()).findByText("de 4");
    within(documentsTable()).getByRole("row", { name: "Contrato-001.pdf" }).focus();

    await user.keyboard("{ArrowDown}");
    expect(await within(viewer()).findByText("de 5")).toBeInTheDocument();
    expect(within(documentsTable()).getByRole("row", { name: "Contrato-002.pdf" })).toHaveFocus();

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
    expect(rowOf("Contrato-001")).toHaveAttribute("aria-selected", "true");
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
    await user.click(await within(documentsTable()).findByRole("row", { name: "Anexo-002.pdf" }));
    await within(viewer()).findByText("de 1");

    const panel = await typeThesePages(user, "1, 2");

    expect(within(panel).queryByText("Solo hay 1 página")).not.toBeInTheDocument();
    await waitFor(() => expect(massSigning.reviewed.at(-1)).toEqual({ only: [1, 2] }));
    expect(
      await within(rowOf("Anexo-002")).findByRole("img", { name: "Solo tiene 1 página" }),
    ).toBeInTheDocument();
  });

  it("signs a page the document in view does not have, measured on one it has", async () => {
    const user = userEvent.setup();
    const massSigning = render();
    await enterMassSigning(user, "Abrir carpeta…");
    await user.click(await within(documentsTable()).findByRole("row", { name: "Anexo-002.pdf" }));
    await within(viewer()).findByText("de 1");
    await typeThesePages(user, "2");
    await waitFor(() => expect(massSigning.reviewed.at(-1)).toEqual({ only: [2] }));

    await user.click(screen.getByRole("button", { name: "Firmar 2 documentos" }));

    await waitFor(() => expect(massSigning.signed).toHaveLength(1));
    expect(massSigning.signed[0]?.placement?.pages).toEqual({ only: [2] });
  });

  it("draws no box on the document in view where it does not fit", async () => {
    const user = userEvent.setup();
    render();
    await enterMassSigning(user, "Abrir carpeta…");
    await typeThesePages(user, "1, 2");
    await screen.findByRole("application", { name: "Recuadro de la firma visible" });

    await user.click(within(documentsTable()).getByRole("row", { name: "Anexo-002.pdf" }));

    await within(viewer()).findByText("de 1");
    await within(rowOf("Anexo-002")).findByRole("img", { name: "Solo tiene 1 página" });
    expect(
      screen.queryByRole("application", { name: "Recuadro de la firma visible" }),
    ).not.toBeInTheDocument();
  });

  it("marks no row as short of pages while the field has an error", async () => {
    const user = userEvent.setup();
    render();
    await enterMassSigning(user, "Abrir carpeta…");
    await typeThesePages(user, "1, 2");
    await within(rowOf("Anexo-002")).findByRole("img", { name: "Solo tiene 1 página" });

    await user.type(screen.getByRole("textbox", { name: "Páginas de la firma visible" }), ", 5-3");

    expect(await screen.findByText(/va al revés/)).toBeInTheDocument();
    expect(
      within(rowOf("Anexo-002")).queryByRole("img", { name: "Solo tiene 1 página" }),
    ).not.toBeInTheDocument();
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
