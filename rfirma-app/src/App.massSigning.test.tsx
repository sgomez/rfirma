import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { aCertificate, document, openPdf, pdfsOf, renderApp } from "./testing/harness";

type User = ReturnType<typeof userEvent.setup>;

const first = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero", pages: 4 });
const second = aMassSigningRow("Contrato-002.pdf", { folder: "Contratos/enero", pages: 5 });
const annex = aMassSigningRow("Anexo-002.pdf", { folder: "Contratos/enero", pages: 1 });
const PAGES = { "Contrato-001.pdf": 4, "Contrato-002.pdf": 5, "Anexo-002.pdf": 1 };

async function enterMassSigning(user: User, gesture: "Ficheros…" | "Carpeta…") {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: gesture }));
}

function documentsTable() {
  return screen.getByRole("table", { name: "Documentos de la Firma masiva" });
}

// Grada A: la pestaña de la Firma masiva, sobre la aplicación entera con sus puertos doblados.
describe("App, la entrada de la Firma masiva", () => {
  it("opens the Firma masiva tab from Ficheros… in the arrow of the open button", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second] }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Ficheros…");

    expect(
      await screen.findByRole("tab", { name: "Firma masiva · 2", selected: true }),
    ).toBeInTheDocument();
    expect(within(documentsTable()).getByText("Contrato-002.pdf")).toBeInTheDocument();
  });

  it("opens the Firma masiva tab from Carpeta…", async () => {
    const user = userEvent.setup();
    renderApp({ massSigning: inMemoryMassSigning({ folder: [first] }), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Carpeta…");

    expect(await screen.findByRole("tab", { name: "Firma masiva · 1" })).toBeInTheDocument();
  });

  it("opens no tab when the dialog is closed without choosing", async () => {
    const user = userEvent.setup();
    renderApp({ massSigning: inMemoryMassSigning(), pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Ficheros…");

    await act(async () => {});
    expect(screen.queryByRole("tab", { name: /Firma masiva/ })).not.toBeInTheDocument();
  });

  it("opens the Firma masiva when several files or a folder are dropped on the window", async () => {
    const massSigning = inMemoryMassSigning({ dropped: [first, second, annex] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await screen.findByRole("button", { name: "Abrir PDF…" });

    act(() => massSigning.drop());

    expect(await screen.findByRole("tab", { name: "Firma masiva · 3" })).toBeInTheDocument();
  });

  it("adds to the same tab when entering again while reviewing", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ files: [first], dropped: [second, annex] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1" });

    act(() => massSigning.drop());

    expect(await screen.findByRole("tab", { name: "Firma masiva · 3" })).toBeInTheDocument();
    expect(screen.getAllByRole("tab", { name: /^Firma masiva/ })).toHaveLength(1);
  });

  it("enters from the native titlebar", async () => {
    const titlebar = inMemoryNativeTitlebar();
    renderApp({
      titlebar,
      massSigning: inMemoryMassSigning({ folder: [first] }),
      pdfs: pdfsOf(PAGES),
    });
    await waitFor(() => expect(titlebar.latest?.labels.massSigningFolder).toBe("Carpeta…"));

    act(() => titlebar.press({ action: "massSigningFolder" }));

    expect(await screen.findByRole("tab", { name: "Firma masiva · 1" })).toBeInTheDocument();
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
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });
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
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });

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
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });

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
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });

    await user.click(screen.getByRole("button", { name: "Cerrar otro.pdf" }));

    await waitFor(() =>
      expect(screen.queryByRole("tab", { name: "otro.pdf" })).not.toBeInTheDocument(),
    );
    expect(
      screen.getByRole("tab", { name: "Firma masiva · 1", selected: true }),
    ).toBeInTheDocument();
    expect(documentsTable()).toBeInTheDocument();
  });

  it("closes its tab and empties the list", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({ files: [first] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1" });

    await user.click(screen.getByRole("button", { name: "Cerrar Firma masiva · 1" }));

    await waitFor(() =>
      expect(screen.queryByRole("tab", { name: /Firma masiva/ })).not.toBeInTheDocument(),
    );
    await expect(massSigning.addDropped()).resolves.toMatchObject({ documents: [] });
  });
});

describe("App, la lista de la Firma masiva", () => {
  it("says the state of each row in a word, without notices", async () => {
    const user = userEvent.setup();
    const massSigning = inMemoryMassSigning({
      files: [
        first,
        aMassSigningRow("Firmado.pdf", { previousSignatures: true }),
        aMassSigningRow("Corto.pdf", { pages: 1, pagesUnresolved: true }),
        aMassSigningRow("Cifrado.pdf", {
          refusal: { situation: "documentEncrypted", detail: "cifrado", attemptsLeft: null },
        }),
      ],
      skipped: 2,
    });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES) });

    await enterMassSigning(user, "Ficheros…");

    expect(await screen.findByRole("tab", { name: "Documentos (4)" })).toBeInTheDocument();
    const rows = within(documentsTable()).getAllByRole("row");
    expect(rows[1]).toHaveTextContent("Contrato-001.pdfContratos/enero4Lista");
    expect(rows[2]).toHaveTextContent("Ya firmado");
    expect(rows[3]).toHaveTextContent("Solo tiene 1 página");
    expect(rows[4]).toHaveTextContent("Fuera: con contraseña");
    expect(within(rows[4] as HTMLElement).getByText("Cifrado.pdf")).toHaveClass(
      "mass-signing__out",
    );
    expect(screen.getByText("2 ficheros saltados: no son PDF")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("adds more documents with Añadir…", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first], folder: [second] }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1" });

    await user.click(screen.getByRole("button", { name: "Añadir…" }));
    await user.click(screen.getByRole("menuitem", { name: "Carpeta…" }));

    expect(await screen.findByRole("tab", { name: "Firma masiva · 2" })).toBeInTheDocument();
  });

  it("says where the batch is saved: beside each original", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [first, second],
        destination: { folder: "Documentos", refusal: null, besideTheOriginals: 2 },
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Ficheros…");

    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Junto a cada original")).toBeInTheDocument();
    expect(within(panel).getByText("<nombre>-firmado.pdf")).toBeInTheDocument();
    expect(within(panel).queryByRole("button", { name: "Cambiar" })).not.toBeInTheDocument();
  });

  it("says where the batch is saved: the destination folder", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [first],
        destination: { folder: "Firmados", refusal: null, besideTheOriginals: 0 },
      }),
      pdfs: pdfsOf(PAGES),
    });

    await enterMassSigning(user, "Ficheros…");

    const panel = await screen.findByRole("region", { name: "Panel de firma" });
    expect(await within(panel).findByText("Firmados")).toBeInTheDocument();
  });
});

describe("App, la plantilla de la Firma masiva", () => {
  it("shows the first document of the batch by default, and another one when chosen", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second, annex] }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Ficheros…");

    await user.click(await screen.findByRole("tab", { name: "Plantilla" }));

    const viewer = screen.getByRole("region", { name: "Visor del documento" });
    expect(await within(viewer).findByText("de 4")).toBeInTheDocument();
    const choice = screen.getByRole("combobox", { name: "Documento de la plantilla" });
    expect(choice).toHaveTextContent("Contrato-001.pdf");

    await user.click(choice);
    await user.click(screen.getByRole("option", { name: "Contrato-002.pdf" }));

    expect(await within(viewer).findByText("de 5")).toBeInTheDocument();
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
    await enterMassSigning(user, "Ficheros…");
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });
    await user.click(await screen.findByRole("switch", { name: "Firma visible" }));
    await user.click(await screen.findByRole("radio", { name: "Todas" }));

    await user.click(screen.getByRole("tab", { name: "memoria.pdf" }));
    await screen.findByRole("tab", { name: "memoria.pdf", selected: true });
    await user.click(screen.getByRole("tab", { name: "Firma masiva · 1" }));
    await screen.findByRole("tab", { name: "Firma masiva · 1", selected: true });
    await user.click(await screen.findByRole("button", { name: "Firmar" }));

    await waitFor(() => expect(massSigning.signed).toHaveLength(1));
    expect(massSigning.signed[0]?.placement?.pages).toBe("all");
  });

  it("says next to the choice that the template document does not have the pages", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({
        files: [first, { ...annex, pagesUnresolved: true }],
      }),
      pdfs: pdfsOf(PAGES),
    });
    await enterMassSigning(user, "Ficheros…");
    await user.click(await screen.findByRole("tab", { name: "Plantilla" }));

    await user.click(screen.getByRole("combobox", { name: "Documento de la plantilla" }));
    await user.click(screen.getByRole("option", { name: "Anexo-002.pdf" }));

    expect(await screen.findByText("Solo tiene 1 página")).toBeInTheDocument();
  });

  it("echoes «Varias» as with a single document, in numbers of the document in front", async () => {
    const user = userEvent.setup();
    renderApp({
      massSigning: inMemoryMassSigning({ files: [first, second] }),
      pdfs: pdfsOf(PAGES),
      certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
    });
    await enterMassSigning(user, "Ficheros…");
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
