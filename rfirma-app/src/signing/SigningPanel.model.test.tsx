import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  aCertificateSection,
  aRubricSection,
  aVisibleSignatureSection,
  certificate,
  renderPanel,
  rubric,
} from "./testing/harness";
import { DEFAULT_VISIBLE_SIGNATURE, type VisibleSignature } from "./visibleSignature";

// Grada A: el modelo y la rúbrica (docs/design/panel-de-firma.md § El modelo, § La rúbrica).
describe("SigningPanel · Modelo y rúbrica", () => {
  it("chooses the complete model", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    renderPanel({
      signature: aVisibleSignatureSection(
        {
          ...DEFAULT_VISIBLE_SIGNATURE,
          enabled: true,
          withRubric: true,
          content: { model: "rubricOnly" },
        },
        { change },
      ),
      rubric: aRubricSection({ value: rubric }),
    });

    await user.click(screen.getByRole("radio", { name: "Completa" }));

    expect(change).toHaveBeenCalledWith(
      expect.objectContaining({ content: { model: "complete" } }),
    );
  });

  it("chooses the rubric-only model and turns «Con rúbrica» on with it", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    renderPanel({
      signature: aVisibleSignatureSection(
        { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true, withRubric: true },
        { change },
      ),
      rubric: aRubricSection({ value: rubric }),
    });

    await user.click(screen.getByRole("radio", { name: "Solo rúbrica" }));

    expect(change).toHaveBeenCalledWith(
      expect.objectContaining({ content: { model: "rubricOnly" }, withRubric: true }),
    );
  });

  it("chooses the custom model with a starting phrase of signer and date", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    renderPanel({
      signature: aVisibleSignatureSection(
        { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true },
        { change },
      ),
    });

    await user.click(screen.getByRole("radio", { name: "Personalizada" }));

    expect(change).toHaveBeenCalledWith(
      expect.objectContaining({
        content: {
          model: "custom",
          phrase: [
            { text: "Visto bueno de " },
            { datum: "signer" },
            { text: ", " },
            { datum: "signedAt" },
          ],
        },
      }),
    );
  });

  it("shows the signer with its identifier masked, exactly as it will be stamped", async () => {
    const user = userEvent.setup();
    const fnmtTest = {
      ...certificate,
      holderName: "EIDAS CERTIFICADO PRUEBAS - 99999999R",
      stampedSigner: "EIDAS CERTIFICADO PRUEBAS - ***9999**",
    };
    const { container } = renderPanel({
      certificate: aCertificateSection({
        kind: "chosen",
        certificate: fnmtTest,
        certificates: [fnmtTest],
      }),
      signature: aVisibleSignatureSection({
        ...DEFAULT_VISIBLE_SIGNATURE,
        enabled: true,
        content: { model: "custom", phrase: [{ datum: "signer" }] },
      }),
    });

    await user.click(screen.getByRole("button", { name: "Dato" }));

    const masked = "EIDAS CERTIFICADO PRUEBAS - ***9999**";
    const menu = screen.getByRole("menu", { name: "Dato" });
    expect(screen.getByRole("textbox", { name: /frase/i })).toHaveTextContent(masked);
    expect(within(menu).getAllByRole("menuitem")[0]).toHaveTextContent(`Firmante${masked}`);
    const thumbnails = Array.from(container.querySelectorAll(".panel__model-lines"));
    expect(thumbnails.map((lines) => lines.textContent).join(" ")).toContain(masked);
    expect(thumbnails.map((lines) => lines.textContent).join(" ")).not.toContain("99999999R");
  });

  it("turns «Con rúbrica» off with a click, when nothing locks it", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    renderPanel({
      signature: aVisibleSignatureSection(
        { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true, withRubric: true },
        { change },
      ),
      rubric: aRubricSection({ value: rubric }),
    });

    await user.click(screen.getByRole("switch", { name: "Con rúbrica" }));

    expect(change).toHaveBeenCalledWith(expect.objectContaining({ withRubric: false }));
  });

  const MISSING_RUBRIC = "Carga una rúbrica o elige otro modelo.";
  const MISSING_PHRASE = "Escribe la frase de la firma.";
  const rubricOnly: VisibleSignature = {
    ...DEFAULT_VISIBLE_SIGNATURE,
    enabled: true,
    withRubric: true,
    content: { model: "rubricOnly" },
  };
  const emptyPhrase: VisibleSignature = {
    ...DEFAULT_VISIBLE_SIGNATURE,
    enabled: true,
    content: { model: "custom", phrase: [] },
  };
  const sign = () => screen.getByRole("button", { name: "Firmar" });

  it("does not sign the rubric-only model without an image, and says why", () => {
    renderPanel({ signature: aVisibleSignatureSection(rubricOnly) });

    expect(sign()).toBeDisabled();
    expect(screen.getByText(MISSING_RUBRIC)).toBeInTheDocument();
  });

  it("signs the rubric-only model once the image is loaded", () => {
    renderPanel({
      signature: aVisibleSignatureSection(rubricOnly),
      rubric: aRubricSection({ value: rubric }),
    });

    expect(sign()).toBeEnabled();
    expect(screen.queryByText(MISSING_RUBRIC)).not.toBeInTheDocument();
  });

  it("leaves only the failure card when the missing image failed to load", () => {
    renderPanel({
      signature: aVisibleSignatureSection(rubricOnly),
      rubric: aRubricSection({
        failure: { situation: "notAnAcceptedImage", detail: "formato no admitido" },
      }),
    });

    expect(sign()).toBeDisabled();
    expect(screen.getByText("No se ha podido usar la imagen")).toBeInTheDocument();
    expect(screen.queryByText(MISSING_RUBRIC)).not.toBeInTheDocument();
  });

  it("does not sign an empty phrase, and marks the field", () => {
    renderPanel({ signature: aVisibleSignatureSection(emptyPhrase) });

    expect(sign()).toBeDisabled();
    expect(screen.getByText(MISSING_PHRASE)).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: /frase/i })).toBeInvalid();
  });

  it("signs with an empty box content while the visible signature is off", () => {
    renderPanel({ signature: aVisibleSignatureSection({ ...rubricOnly, enabled: false }) });

    expect(sign()).toBeEnabled();
  });

  it("signs the text when «Con rúbrica» is on without an image", () => {
    renderPanel({
      signature: aVisibleSignatureSection({
        ...DEFAULT_VISIBLE_SIGNATURE,
        enabled: true,
        withRubric: true,
      }),
    });

    expect(sign()).toBeEnabled();
  });
});
