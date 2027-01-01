import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { aCertificate, pdfsOf, renderApp } from "./testing/harness";

type User = ReturnType<typeof userEvent.setup>;

// Grada A: las casillas de la Firma en lote, sobre la aplicación entera con sus puertos doblados.

async function enterMassSigning(user: User, gesture: "Carpeta…") {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: gesture }));
}

const encrypted = {
  situation: "documentEncrypted",
  detail: "cifrado",
  attemptsLeft: null,
} as const;

const withProblems = {
  situation: "previousSignaturesWithProblems",
  detail: "firmas previas con problemas",
  attemptsLeft: null,
} as const;

function rowGroup(name: string) {
  return screen.getByRole("row", { name });
}

describe("App, las casillas de la Firma en lote", () => {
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
    await enterMassSigning(user, "Carpeta…");
    await screen.findByRole("treegrid", { name: "Documentos de la firma en lote" });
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

    await enterMassSigning(user, "Carpeta…");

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

  it("leaves the document in focus out with the space bar", async () => {
    const { user, massSigning } = await enterFolder();
    screen.getByRole("row", { name: "Contrato-001.pdf" }).focus();

    await user.keyboard(" ");

    expect(massSigning.marks).toEqual([{ ids: [january1.id], included: false }]);
  });

  it("names its tab after how many are marked", async () => {
    const { user } = await enterFolder();

    await user.click(screen.getByRole("checkbox", { name: "Incluir Contrato-001.pdf" }));

    expect(await screen.findByRole("tab", { name: "2 documentos" })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "3 documentos" })).not.toBeInTheDocument();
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

  describe("with a subfolder inside a subfolder", () => {
    const contract = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero" });
    const receipt = aMassSigningRow("Recibo.pdf", { folder: "Contratos/enero/recibos" });

    async function enterNested() {
      const user = userEvent.setup();
      const massSigning = inMemoryMassSigning({ folder: [contract, receipt] });
      renderApp({ massSigning, pdfs: pdfsOf({ "Contrato-001.pdf": 4, "Recibo.pdf": 1 }) });
      await enterMassSigning(user, "Carpeta…");
      await screen.findByRole("checkbox", { name: "Incluir enero" });
      return { user, massSigning };
    }

    it("marks the documents of its subfolders with the checkbox of a folder", async () => {
      const { user, massSigning } = await enterNested();

      await user.click(screen.getByRole("checkbox", { name: "Incluir enero" }));

      expect(massSigning.marks).toEqual([{ ids: [receipt.id, contract.id], included: false }]);
      await waitFor(() =>
        expect(screen.getByRole("checkbox", { name: "Incluir recibos" })).not.toBeChecked(),
      );
    });

    it("leaves the checkbox of a folder half way when only its subfolder is unmarked", async () => {
      const { user } = await enterNested();

      await user.click(screen.getByRole("checkbox", { name: "Incluir Recibo.pdf" }));

      await waitFor(() =>
        expect(screen.getByRole("checkbox", { name: "Incluir enero" })).toBePartiallyChecked(),
      );
      expect(screen.getByRole("checkbox", { name: "Incluir recibos" })).not.toBeChecked();
    });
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

    await enterMassSigning(user, "Carpeta…");

    const box = await screen.findByRole("checkbox", { name: "Incluir Cifrado.pdf" });
    expect(box).toBeDisabled();
    expect(box).not.toBeChecked();
  });

  it("leaves out a document whose previous signatures have problems, with its reason as the name of its icon", async () => {
    const user = userEvent.setup();
    const folder = "Contratos/enero";
    const good = aMassSigningRow("Contrato-001.pdf", { folder });
    const altered = aMassSigningRow("Alterado.pdf", {
      folder,
      refusal: withProblems,
      included: false,
    });
    const massSigning = inMemoryMassSigning({ folder: [good, altered] });
    renderApp({ massSigning, pdfs: pdfsOf(PAGES_4) });
    await enterMassSigning(user, "Carpeta…");

    const box = await screen.findByRole("checkbox", { name: "Incluir Alterado.pdf" });
    expect(
      within(rowGroup("Alterado.pdf")).getByRole("img", { name: "Tiene firmas con problemas" }),
    ).toBeInTheDocument();
    expect(box).toBeDisabled();
    expect(screen.getByRole("button", { name: "Firmar 1 documento" })).toBeInTheDocument();

    await user.click(screen.getByRole("checkbox", { name: "Incluir enero" }));
    await user.click(screen.getByRole("checkbox", { name: "Incluir enero" }));

    expect(massSigning.marks.map(({ ids }) => ids)).toEqual([[good.id], [good.id]]);
    expect(box).not.toBeChecked();
    expect(await screen.findByRole("button", { name: "Firmar 1 documento" })).toBeInTheDocument();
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
