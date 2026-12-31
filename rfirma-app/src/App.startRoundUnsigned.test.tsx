import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { inMemoryGoogleAccount } from "./rounds/googleAccount";
import type { CreatedRound, RoundsBackend, SharedRound } from "./rounds/round";
import {
  aSigner,
  CREATED,
  deferred,
  MB,
  rounds,
  START,
  sharing,
} from "./rounds/testing/startRound";
import type { Certificate } from "./signing/certificate";
import { previousSignatureOf, reportOf } from "./signing/testing/harness";
import { DEFAULT_VISIBLE_SIGNATURE } from "./signing/visibleSignature";
import { aCertificate, document, openPdf, pdfsOf, renderApp } from "./testing/harness";

const THEIRS = previousSignatureOf({ name: "PEÑA GIL LUIS" });
const NOTICE = "Tú no firmas. Si también tienes que firmar, hazlo antes de crear el enlace.";
const RECT = { x0: 250, y0: 50, x1: 450, y1: 100 };

const withoutSigning = (overrides: Partial<RoundsBackend> = {}) =>
  rounds({
    organizer: vi.fn(async () => sharing({ kind: "withoutSigning" })),
    ...overrides,
  });

/** Un PDF que la persona no ha firmado, en un equipo sin certificados si no se dice otra cosa. */
async function openUnsigned(options: Parameters<typeof renderApp>[0] = {}) {
  const user = userEvent.setup();
  renderApp({
    documents: [document("contrato.pdf", { placement: { rect: RECT, pages: "all" } })],
    pdfs: pdfsOf({ "contrato.pdf": 2 }),
    signer: aSigner(),
    rounds: withoutSigning(),
    googleAccount: inMemoryGoogleAccount("signedIn"),
    ...options,
  });
  await openPdf(user);
  await screen.findByRole("region", { name: "Panel de firma" });
  return user;
}

const withCertificate = { list: async () => [{ ...aCertificate, remembered: true }] };
const signedByOthers = () => aSigner({ previousSignatures: async () => reportOf([THEIRS]) });

async function askNames(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: START }));
  return screen.findByRole("region", { name: "¿Quién firma?" });
}

async function write(user: UserEvent, names: readonly string[]) {
  const column = await askNames(user);
  await user.click(within(column).getByRole("textbox", { name: "Persona 1" }));
  await user.paste(names.join("\n"));
  return column;
}

const createButton = (column: HTMLElement) =>
  within(column).getByRole("button", { name: "Crear enlace" });

const people = (count: number) => Array.from({ length: count }, (_, index) => `Persona ${index}`);

describe("offering to start a joint signing before signing", () => {
  it("is offered below «Firmar», as a secondary button, with no certificate at all", async () => {
    await openUnsigned();

    const start = await screen.findByRole("button", { name: START });
    const sign = screen.getByRole("button", { name: "Firmar" });
    expect(start).toBeEnabled();
    expect(start).toHaveClass("rf-btn--secondary");
    expect(sign).toHaveClass("rf-btn--primary");
    expect(sign.compareDocumentPosition(start)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it("says the PDF does not fit, and still lets the person sign it", async () => {
    const organizer = vi.fn(async () => sharing({ kind: "withoutSigning" }, 32 * MB));
    await openUnsigned({
      certificates: withCertificate,
      rounds: withoutSigning({ organizer }),
    });

    const start = await screen.findByRole("button", { name: START });
    expect(start).toBeDisabled();
    expect(start).toHaveAccessibleDescription(
      "Este PDF ocupa 32 MB. Para una firma conjunta, 25 MB como mucho.",
    );
    await waitFor(() => expect(screen.getByRole("button", { name: "Firmar" })).toBeEnabled());
  });

  it("is disabled while signing", async () => {
    const gate = deferred<void>();
    const user = await openUnsigned({
      certificates: withCertificate,
      signer: aSigner({
        sign: async () => {
          await gate.promise;
          return { ok: true, value: undefined };
        },
      }),
    });
    const sign = screen.getByRole("button", { name: "Firmar" });
    await waitFor(() => expect(sign).toBeEnabled());
    await screen.findByRole("button", { name: START });

    await user.click(sign);

    await waitFor(() =>
      expect(screen.getByRole("button", { name: START, hidden: true })).toBeDisabled(),
    );
    gate.resolve();
  });

  it("waits for the first search of certificates when the PDF already has signatures", async () => {
    const search = deferred<readonly Certificate[]>();
    const backend = withoutSigning();
    await openUnsigned({
      signer: signedByOthers(),
      rounds: backend,
      certificates: { list: () => search.promise },
    });
    await screen.findByRole("button", { name: /Ver firmas/ });
    await new Promise((done) => setTimeout(done, 0));
    expect(screen.queryByRole("button", { name: START })).not.toBeInTheDocument();

    search.resolve([]);

    expect(await screen.findByRole("button", { name: START })).toBeEnabled();
  });

  it("does not wait for the certificates on a PDF without signatures", async () => {
    await openUnsigned({ certificates: { list: () => new Promise(() => {}) } });

    expect(await screen.findByRole("button", { name: START })).toBeEnabled();
  });
});

describe("saying who signs without signing", () => {
  it("shows no organizer and says the person does not sign", async () => {
    const user = await openUnsigned();
    const column = await askNames(user);

    expect(within(column).getByText(NOTICE)).toBeInTheDocument();
    expect(column).not.toHaveTextContent("(tú)");
    expect(createButton(column)).toBeDisabled();
    expect(screen.getByText("Sin firmas")).toBeInTheDocument();
  });

  it("shows the signatures of the document on the right", async () => {
    const user = await openUnsigned({ signer: signedByOthers() });
    await askNames(user);

    expect(screen.getByRole("region", { name: "Firmas del documento" })).toBeInTheDocument();
  });

  it("creates the link with a single name, without signing", async () => {
    const backend = withoutSigning();
    const user = await openUnsigned({ rounds: backend });
    const column = await write(user, ["Ana Ruiz", ""]);

    await user.click(createButton(column));

    await screen.findByRole("dialog", { name: "Enlace creado" });
    expect(backend.create).toHaveBeenCalledExactlyOnceWith(
      "id-contrato.pdf",
      ["Ana Ruiz"],
      false,
      expect.any(Function),
    );
  });

  it("takes ten people, and says so past that", async () => {
    const user = await openUnsigned();
    const column = await write(user, people(10));
    expect(createButton(column)).toBeEnabled();
    expect(within(column).queryByRole("alert")).not.toBeInTheDocument();

    await user.type(within(column).getByRole("textbox", { name: "Persona 11" }), "Ana");

    expect(within(column).getByRole("alert")).toHaveTextContent(/^Máximo, 10 personas\.$/);
    expect(createButton(column)).toBeDisabled();
  });

  it("shows no signature box, nor the stamp composed in it", async () => {
    const painted: string[] = [];
    const pdfNamed = async (name: string) => {
      const source = await pdfsOf({ name: 2 }).open(document("name"));
      if (!source.ok) throw new Error(name);
      return {
        ...source.pdf,
        getPage: async (number: number) => {
          painted.push(name);
          return source.pdf.getPage(number);
        },
      };
    };
    const original = await pdfNamed("original");
    const stamped = await pdfNamed("stamped");
    const user = await openUnsigned({
      certificates: withCertificate,
      initialSignature: { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true },
      pdfs: { open: async () => ({ ok: true, pdf: original, sizeBytes: 1200 }) },
      stamps: { compose: async () => ({ ok: true, pdf: stamped }) },
    });
    await waitFor(() => expect(painted.at(-1)).toBe("stamped"));
    expect(screen.getByRole("application")).toBeInTheDocument();

    await askNames(user);

    expect(screen.queryByRole("application")).not.toBeInTheDocument();
    await waitFor(() => expect(painted.at(-1)).toBe("original"));
  });
});

describe("the link created without signing", () => {
  const SHARED: SharedRound = {
    id: "ronda",
    documentName: "contrato.pdf",
    signers: [
      { name: "Ana Ruiz", organizer: false, state: "pending", signature: null },
      { name: "Luis Peña", organizer: false, state: "pending", signature: null },
    ],
    expiresAt: CREATED.expiresAt,
    expired: false,
    signatures: reportOf([]),
  };

  async function create(overrides: Partial<RoundsBackend>) {
    const user = await openUnsigned({ rounds: withoutSigning(overrides) });
    const column = await write(user, ["Ana Ruiz", "Luis Peña"]);
    await user.click(createButton(column));
    const dialog = await screen.findByRole("dialog", { name: "Enlace creado" });
    await user.click(within(dialog).getByRole("button", { name: "Cerrar" }));
    return within(screen.getByRole("region", { name: "Quién firma" }));
  }

  it("starts at no signatures", async () => {
    const column = await create({
      open: async () => SHARED,
      participant: async () => ({ signer: null, signs: false, signed: false }),
    });

    expect(column.getByText("0 de 2 firmas")).toBeInTheDocument();
    expect(column.getAllByRole("listitem")).toHaveLength(2);
  });

  it("starts at no signatures when it could not be opened", async () => {
    const column = await create({
      open: () => Promise.reject({ situation: "driveUnreachable", detail: "x" }),
    });

    expect(column.getByText("0 de 2 firmas")).toBeInTheDocument();
    expect(column.getAllByRole("listitem")).toHaveLength(2);
    expect(column.queryByText(/\(tú\)/)).not.toBeInTheDocument();
  });

  it("is created as it was shown, even if a signature is recognized meanwhile", async () => {
    const gate = deferred<CreatedRound>();
    const search = deferred<readonly Certificate[]>();
    let found = false;
    const user = await openUnsigned({
      certificates: { list: () => search.promise },
      rounds: rounds({
        organizer: vi.fn(async () =>
          sharing(
            found ? { kind: "signing", name: "SOLER GIL MARTA" } : { kind: "withoutSigning" },
          ),
        ),
        create: () => gate.promise,
      }),
    });
    const column = await write(user, ["Ana Ruiz"]);
    await user.click(createButton(column));

    found = true;
    await act(async () => {
      search.resolve([aCertificate]);
      await new Promise((done) => setTimeout(done, 0));
    });

    expect(screen.getByRole("region", { name: "¿Quién firma?" })).not.toHaveTextContent("(tú)");
    gate.resolve(CREATED);
  });

  it("says a PDF that cannot be shared needs no signature of the person", async () => {
    const user = await openUnsigned({
      rounds: withoutSigning({
        create: () => Promise.reject({ situation: "roundNotReadyToShare", detail: "no" }),
      }),
    });
    const column = await write(user, ["Ana Ruiz"]);
    await user.click(createButton(column));

    expect(await within(column).findByRole("alert")).toHaveTextContent(
      "Tiene que admitir más firmas y no llevar ninguna no válida. Si ya lo firmaste con una tarjeta, conéctala.",
    );
  });
});
