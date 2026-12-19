import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { pdfsOf, renderApp } from "./testing/harness";

const first = aMassSigningRow("Contrato-001.pdf", { folder: "Contratos/enero", pages: 4 });
const second = aMassSigningRow("Contrato-002.pdf", { folder: "Contratos/enero", pages: 5 });
const PAGES = { "Contrato-001.pdf": 4, "Contrato-002.pdf": 5 };

async function enterMassSigning(
  user: ReturnType<typeof userEvent.setup>,
  gesture: "Abrir carpeta…",
) {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: gesture }));
}

describe("App, el destino de la Firma masiva", () => {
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
