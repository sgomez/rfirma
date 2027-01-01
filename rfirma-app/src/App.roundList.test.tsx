import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { inMemoryRecents } from "./documents/recents";
import {
  inMemoryRounds,
  type RememberedRound,
  type RoundsBackend,
  type SharedRound,
  type SomeoneSigned,
} from "./rounds/round";
import { aRememberedRound } from "./rounds/testing/remembered";
import { LOOK_AGAIN_MS } from "./rounds/useRoundsInHand";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { reportOf } from "./signing/testing/harness";
import { aCertificate, document, openPdf, pdfsOf, renderApp, row } from "./testing/harness";

const MINUTES = aRememberedRound("Acta.pdf", { status: "awaitsYou", missing: 3 });
const CONTRACT = aRememberedRound("Contrato.pdf", { missing: 2, yours: true });
const BUDGET = aRememberedRound("Presupuesto.pdf", { status: "signedByAll", missing: 0 });
const AGREEMENT = aRememberedRound("Convenio.pdf", { status: "expired", missing: 1 });
const ANNEX = aRememberedRound("Anexo.pdf", { status: "noLongerShared", missing: 4 });

function sharedOf(
  { id, documentName }: RememberedRound,
  { luis = "pending" }: { luis?: SharedRound["signers"][number]["state"] } = {},
): SharedRound {
  const signer = { organizer: false, signature: null };
  return {
    id,
    documentName,
    signers: [
      { ...signer, name: "Marta Soler", organizer: true, state: "signed" },
      { ...signer, name: "Luis Peña", state: luis },
      { ...signer, name: "Ana Ruiz", state: "pending" },
    ],
    expiresAt: new Date(2027, 0, 5, 12).getTime() / 1000,
    expired: false,
    signatures: reportOf([]),
  };
}

type Options = Parameters<typeof renderApp>[0];

function start(
  known: readonly RememberedRound[],
  overrides: Partial<RoundsBackend> = {},
  options: Options = {},
) {
  let remembered = known;
  type Listener = Parameters<RoundsBackend["onChanged"]>[0];
  const listeners = new Set<Listener>();
  const openAgain = vi.fn<RoundsBackend["openAgain"]>(async (id) => {
    const round = known.find((one) => one.id === id) ?? MINUTES;
    remembered = remembered.map((one) => (one.id === id ? { ...one, news: false } : one));
    return sharedOf(round);
  });
  const forget = vi.fn(async (id: string) => {
    remembered = remembered.filter((one) => one.id !== id);
  });
  const backend = inMemoryRounds({
    list: async () => [...remembered],
    openAgain,
    forget,
    onChanged: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    ...overrides,
  });
  const user = userEvent.setup();
  renderApp({
    rounds: backend,
    pdfs: pdfsOf({
      "Acta.pdf": 1,
      "Contrato.pdf": 4,
      "Presupuesto.pdf": 1,
      "Convenio.pdf": 1,
      "otro.pdf": 2,
    }),
    documents: [document("otro.pdf")],
    ...options,
  });
  const change = async (rounds: readonly RememberedRound[], signed: SomeoneSigned[] = []) => {
    remembered = rounds;
    await act(async () => {
      for (const listener of listeners) listener(rounds, signed);
    });
  };
  return { user, openAgain, forget, change, remember: (now: typeof known) => (remembered = now) };
}

const center = () => screen.findByRole("region", { name: "Firmas conjuntas" });
const tab = (name: string) => screen.findByRole("tab", { name, selected: true });
const luisSigns: SomeoneSigned = {
  id: CONTRACT.id,
  documentName: "Contrato.pdf",
  name: "Luis Peña",
};
const SIGNED = "Luis Peña ha firmado Contrato.pdf";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function menu(user: UserEvent) {
  await user.click(await screen.findByRole("button", { name: "Más formas de abrir" }));
  return within(screen.getByRole("menu"));
}

describe("the joint signings of the open menu", () => {
  it("lists the five states between the ways to open and the recents, with a dot on the news", async () => {
    const { user } = start(
      [MINUTES, { ...CONTRACT, news: true }, BUDGET, AGREEMENT, ANNEX],
      {},
      { recents: inMemoryRecents([row("factura.pdf")]) },
    );
    await center();

    const open = await menu(user);

    const entries = open.getAllByRole("menuitem").map((entry) => entry.textContent);
    expect(entries.filter((text) => text !== "")).toEqual([
      "PDF…Ctrl+O",
      "Carpeta…",
      "Enlace…",
      "Acta.pdfFalta tu firma",
      "Contrato.pdfFaltan 2 firmas",
      "Presupuesto.pdfFirmado por todos",
      "Convenio.pdfCaducado",
      "Anexo.pdfYa no se comparte",
      expect.stringMatching(/^factura\.pdf/),
      "Vaciar la lista",
    ]);
    expect(open.getAllByRole("img", { name: "Hay novedades" })).toHaveLength(1);
    expect(open.getByRole("menuitem", { name: /^Contrato.*Hay novedades$/ })).toBeInTheDocument();
  });

  it("does not open one that is no longer shared", async () => {
    const { user } = start([MINUTES, ANNEX]);
    await center();

    const open = await menu(user);

    expect(open.getByRole("menuitem", { name: /^Anexo/ })).toBeDisabled();
    expect(open.getByRole("menuitem", { name: /^Acta/ })).toBeEnabled();
  });

  it("removes only the ones someone else organizes, and closes their tab", async () => {
    const { user, forget } = start([MINUTES, CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Acta/ }));
    await tab("Acta.pdf");
    const open = await menu(user);
    expect(
      open.queryByRole("menuitem", { name: "Quitar Contrato.pdf de la lista" }),
    ).not.toBeInTheDocument();

    await user.click(open.getByRole("menuitem", { name: "Quitar Acta.pdf de la lista" }));

    await waitFor(() => expect(screen.queryByRole("tab", { name: "Acta.pdf" })).toBeNull());
    expect(forget).toHaveBeenCalledExactlyOnceWith(MINUTES.id);
    const left = within(await center());
    expect(left.queryByText("Acta.pdf")).not.toBeInTheDocument();
    expect(left.getByText("Contrato.pdf")).toBeInTheDocument();
  });

  it("keeps the tab of one that could not be removed, and says why", async () => {
    const forget = async () => Promise.reject({ situation: "roundKeyringClosed", detail: "x" });
    const { user } = start([MINUTES], { forget });
    await user.click(within(await center()).getByRole("button", { name: /^Acta/ }));
    await tab("Acta.pdf");

    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: "Quitar Acta.pdf de la lista" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "El llavero del escritorio no responde",
    );
    expect(await tab("Acta.pdf")).toBeInTheDocument();
  });

  it("has them again after closing their tab, in the menu and with nothing open", async () => {
    const { user, openAgain } = start([CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    await user.click(screen.getByRole("button", { name: "Cerrar Contrato.pdf" }));
    expect(within(await center()).getByText("Contrato.pdf")).toBeInTheDocument();

    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: /^Contrato/ }));

    expect(await tab("Contrato.pdf")).toBeInTheDocument();
    expect(openAgain.mock.calls).toEqual([[CONTRACT.id], [CONTRACT.id]]);
  });

  it("goes to the tab of one that is already open, without opening it again", async () => {
    const { user, openAgain } = start([CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    await openPdf(user);
    await tab("otro.pdf");

    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: /^Contrato/ }));

    expect(await tab("Contrato.pdf")).toBeInTheDocument();
    expect(openAgain).toHaveBeenCalledOnce();
  });
});

describe("the joint signings with nothing open", () => {
  it.each([
    ["with the welcome", true],
    ["without it", false],
  ])("are in the centre, %s, and go away with a document in front", async (_, showWelcome) => {
    const { user } = start([MINUTES, CONTRACT], {}, { settings: { showWelcome } });

    const rows = within(await center()).getAllByRole("button", { name: /^(Acta|Contrato)/ });
    expect(rows.map((each) => each.textContent)).toEqual([
      "Acta.pdfFalta tu firma",
      "Contrato.pdfFaltan 2 firmas",
    ]);

    await openPdf(user);
    await tab("otro.pdf");
    expect(screen.queryByRole("region", { name: "Firmas conjuntas" })).not.toBeInTheDocument();
  });

  it("are not under the drop zone of a document that cannot be read", async () => {
    const { user } = start([CONTRACT], {}, { documents: [document("roto.pdf")] });
    await center();

    await openPdf(user);

    await tab("roto.pdf");
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Firmas conjuntas" })).not.toBeInTheDocument();
  });

  it("have no section of their own until there is one", async () => {
    const { user, change } = start([], {}, { settings: { showWelcome: true } });
    const open = await menu(user);
    expect(open.queryByText("Firmas conjuntas")).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByText("Firmas conjuntas")).not.toBeInTheDocument();

    await change([CONTRACT]);

    expect(await center()).toBeInTheDocument();
  });

  it("include the one whose message has just been pasted", async () => {
    const { user, remember } = start([], {
      open: async () => {
        remember([MINUTES]);
        return sharedOf(MINUTES);
      },
    });
    await user.click(await screen.findByRole("button", { name: "Abrir enlace…" }));
    await user.click(await screen.findByRole("textbox", { name: /^Pega/ }));
    await user.paste("rfirma://ronda/a#b");
    await tab("Acta.pdf");

    await user.click(screen.getByRole("button", { name: "Cerrar Acta.pdf" }));

    expect(within(await center()).getByText("Acta.pdf")).toBeInTheDocument();
  });

  it("stay after emptying the recents and after turning the activity off", async () => {
    const { user } = start(
      [CONTRACT],
      {},
      { recents: inMemoryRecents([row("factura.pdf")]), settings: { showWelcome: true } },
    );
    await center();
    await user.click(await screen.findByRole("button", { name: "Vaciar la lista" }));
    expect(await screen.findByText("Aún no has abierto ningún documento")).toBeInTheDocument();
    expect(within(await center()).getByText("Contrato.pdf")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Menú" }));
    await user.click(screen.getByRole("menuitem", { name: "Preferencias…" }));
    await user.click(await screen.findByRole("switch", { name: /Recordar mi actividad/ }));
    await user.click(screen.getByRole("button", { name: "Borrar y apagar" }));
    await user.click(screen.getByRole("button", { name: "Cerrar" }));

    expect(within(await center()).getByText("Contrato.pdf")).toBeInTheDocument();
  });
});

describe("opening one from the list", () => {
  it("says it is opening, and that there is no connection, and tries again", async () => {
    let fail: (thrown: unknown) => void = () => {};
    const openAgain = vi
      .fn<RoundsBackend["openAgain"]>()
      .mockImplementationOnce(
        () =>
          new Promise((_, reject) => {
            fail = reject;
          }),
      )
      .mockResolvedValue(sharedOf(CONTRACT));
    const { user } = start([CONTRACT], { openAgain });
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    expect(await screen.findByText("Abriendo…")).toBeInTheDocument();

    await act(async () => fail({ situation: "driveUnreachable", detail: "timeout" }));
    expect(screen.queryByText("Abriendo…")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Sin conexión");
    await user.click(screen.getByRole("button", { name: "Reintentar" }));

    expect(await tab("Contrato.pdf")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("does not take the place of a document being signed, which keeps its outcome", async () => {
    let arrive: (round: SharedRound) => void = () => {};
    let finish: () => void = () => {};
    const openAgain = () => new Promise<SharedRound>((resolve) => (arrive = resolve));
    const { user } = start(
      [MINUTES],
      { openAgain },
      {
        documents: [
          document("otro.pdf", {
            placement: { rect: { x0: 9, y0: 9, x1: 99, y1: 99 }, pages: "all" },
          }),
        ],
        certificates: { list: async () => [{ ...aCertificate, remembered: true }] },
        signer: {
          presign: async () => ({ ok: true, value: { kind: "typedOnScreen" } }),
          sign: async () => ({ ok: true, value: undefined }),
          postsign: () =>
            new Promise((resolve) => {
              finish = () =>
                resolve({
                  ok: true,
                  value: { name: "otro-firmado.pdf", folder: "Documentos", sizeBytes: 1200 },
                });
            }),
          padesLowerLeft: async (placement) => [placement.rect[0], placement.rect[1]],
          previousSignatures: async () => reportOf([]),
          signedDocumentSignatures: async () => reportOf([]),
          discard: async () => {},
        },
      },
    );
    await center();
    await openPdf(user);
    await tab("otro.pdf");
    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: /^Acta/ }));
    const sign = await screen.findByRole("button", { name: "Firmar" });
    await waitFor(() => expect(sign).toBeEnabled());
    await user.click(sign);

    await act(async () => arrive(sharedOf(MINUTES)));
    await act(async () => finish());

    expect(await screen.findByRole("button", { name: "Abrir el PDF" })).toBeInTheDocument();
    expect(await tab("otro.pdf")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Acta.pdf" })).toBeEnabled();
  });

  it("dims the row of one whose link opens nothing any more", async () => {
    const { user, remember } = start([MINUTES], {
      openAgain: async () => {
        remember([{ ...MINUTES, status: "noLongerShared" }]);
        return Promise.reject({ situation: "roundLinkGone", detail: "404" });
      },
    });

    await user.click(within(await center()).getByRole("button", { name: /^Acta/ }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Este enlace ya no funciona");
    expect(screen.queryByRole("button", { name: "Reintentar" })).not.toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Acta.pdfYa no se comparte" })).toBeDisabled(),
    );
  });

  it("asks to update for one made by a newer rFirma, and keeps its row to press again", async () => {
    const openAgain = vi.fn<RoundsBackend["openAgain"]>(async () =>
      Promise.reject({ situation: "roundNeedsNewerApp", detail: "x" }),
    );
    const { user } = start([MINUTES], { openAgain });
    const row = async () => within(await center()).getByRole("button", { name: /^Acta/ });

    await user.click(await row());

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Necesitas una versión más nueva de rFirma. Actualiza rFirma y vuelve a abrir el enlace.",
    );
    expect(screen.queryByRole("button", { name: "Reintentar" })).not.toBeInTheDocument();
    await user.click(await row());
    expect(openAgain).toHaveBeenCalledTimes(2);
  });

  it("asks for the message of one whose link the keyring has lost", async () => {
    const { user } = start([MINUTES], {
      openAgain: async () => Promise.reject({ situation: "roundLinkLost", detail: "x" }),
    });

    await user.click(within(await center()).getByRole("button", { name: /^Acta/ }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Este equipo ya no tiene el enlace. Pega otra vez el mensaje.",
    );
  });
});

describe("when someone signs one the person organizes", () => {
  it("tells it with what else is in front, and «Ver» takes there with what is new", async () => {
    const { user, change, openAgain } = start([CONTRACT]);
    await center();
    await openPdf(user);
    await tab("otro.pdf");
    await change([{ ...CONTRACT, missing: 1, news: true }], [luisSigns]);
    expect(await screen.findByRole("status")).toHaveTextContent(SIGNED);
    openAgain.mockResolvedValue(sharedOf(CONTRACT, { luis: "signed" }));

    await user.click(screen.getByRole("button", { name: "Ver" }));

    await tab("Contrato.pdf");
    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
    expect(screen.queryByText(SIGNED)).not.toBeInTheDocument();
  });

  it("says nothing of the one in front, which shows what is new by itself", async () => {
    const pdfs = pdfsOf({ "Contrato.pdf": 4 });
    const read = vi.spyOn(pdfs, "open");
    const { user, change, openAgain } = start([CONTRACT, MINUTES], {}, { pdfs });
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    expect(await screen.findByText("1 de 3 firmas")).toBeInTheDocument();
    expect(openAgain).toHaveBeenCalledOnce();
    openAgain.mockResolvedValue(sharedOf(CONTRACT, { luis: "signed" }));
    read.mockClear();

    await change([{ ...CONTRACT, missing: 1, news: true }, MINUTES], [luisSigns]);

    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
    expect(openAgain).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(read).toHaveBeenCalledOnce());
    expect(screen.queryByText(SIGNED)).not.toBeInTheDocument();
  });

  it("tells it with Preferences over its tab, and «Ver» leaves them", async () => {
    const { user, change } = start([CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    await user.click(screen.getByRole("button", { name: "Menú" }));
    await user.click(screen.getByRole("menuitem", { name: "Preferencias…" }));

    await change([{ ...CONTRACT, news: true }], [luisSigns]);
    expect(await screen.findByText(SIGNED)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ver" }));

    expect(await tab("Contrato.pdf")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Preferencias" })).not.toBeInTheDocument();
  });

  it("tells each of the people who have signed, one after the other", async () => {
    const { user, change } = start([CONTRACT]);
    await center();
    await change([{ ...CONTRACT, news: true }], [luisSigns, { ...luisSigns, name: "Ana Ruiz" }]);
    expect(await screen.findByText(SIGNED)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Descartar" }));

    expect(screen.getByText("Ana Ruiz ha firmado Contrato.pdf")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Descartar" }));
    expect(screen.queryByText(/ha firmado/)).not.toBeInTheDocument();
  });

  it("says of the one in front that it is no longer shared, if reading it finds nothing", async () => {
    const { user, change, openAgain } = start([MINUTES]);
    await user.click(within(await center()).getByRole("button", { name: /^Acta/ }));
    await tab("Acta.pdf");
    openAgain.mockRejectedValue({ situation: "roundLinkGone", detail: "404" });

    await change([{ ...MINUTES, news: true }]);

    expect(await screen.findByRole("alert")).toHaveTextContent("Ya no se puede firmar");
    expect(screen.getByText("Ya no se comparte")).toBeInTheDocument();
  });

  it("does not insist without a connection on reading the one in front", async () => {
    const { user, change, openAgain } = start([CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    openAgain.mockRejectedValue({ situation: "driveUnreachable", detail: "x" });

    await change([{ ...CONTRACT, news: true }], [luisSigns]);

    await waitFor(() => expect(openAgain).toHaveBeenCalledTimes(2));
    await act(() => wait(30));
    expect(openAgain).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("reading the one in front after a notice", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  const LOOPING = 10;
  // Un solo `act` juntaría en un render que el punto se quite y vuelva.
  const settle = async () => {
    for (let turn = 0; turn < 30; turn += 1) await act(() => wait(2));
  };

  it("happens once for each notice, even if the list cannot forget what is new", async () => {
    let listed = [CONTRACT];
    const list = async () => {
      await wait(5);
      return listed;
    };
    const { user, change, openAgain } = start([CONTRACT], { list });
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    listed = [{ ...CONTRACT, news: true }];
    openAgain.mockClear();
    openAgain.mockImplementation(async () =>
      openAgain.mock.calls.length < LOOPING ? sharedOf(CONTRACT) : new Promise(() => {}),
    );

    await change(listed, [luisSigns]);
    await settle();
    expect(openAgain).toHaveBeenCalledTimes(1);

    await change(listed, [luisSigns]);
    await settle();
    expect(openAgain).toHaveBeenCalledTimes(2);
  });

  it("happens again when another notice arrives halfway, after finishing", async () => {
    const { user, change, openAgain } = start([CONTRACT]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    openAgain.mockClear();
    let finish: (round: SharedRound) => void = () => {};
    openAgain.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
    openAgain.mockResolvedValue(sharedOf(CONTRACT, { luis: "signed" }));
    const news = [{ ...CONTRACT, news: true }];

    await change(news);
    await change(news, [luisSigns]);
    expect(openAgain).toHaveBeenCalledTimes(1);
    await act(async () => finish(sharedOf(CONTRACT)));
    await settle();

    expect(openAgain).toHaveBeenCalledTimes(2);
    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
  });

  it("happens on going to the tab of another one with news", async () => {
    const { user, change, openAgain } = start([CONTRACT, MINUTES]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: /^Acta/ }));
    await tab("Acta.pdf");
    openAgain.mockClear();
    await change([{ ...CONTRACT, news: true }, MINUTES]);
    await settle();
    expect(openAgain).not.toHaveBeenCalled();

    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));
    await settle();

    expect(openAgain).toHaveBeenCalledExactlyOnceWith(CONTRACT.id);
  });

  it("does not happen if its pasted link has already read it", async () => {
    const open = async () => sharedOf(CONTRACT);
    const { user, change, openAgain } = start([CONTRACT], { open });
    await center();
    await change([{ ...CONTRACT, news: true }]);

    await user.click(await screen.findByRole("button", { name: "Abrir enlace…" }));
    await user.click(await screen.findByRole("textbox", { name: /^Pega/ }));
    await user.paste("rfirma://ronda/a#b");
    await tab("Contrato.pdf");
    await settle();

    expect(openAgain).not.toHaveBeenCalled();
  });

  it("does not happen if waiting for someone else to sign has already read it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const lookAgain = vi.fn(async () => sharedOf(CONTRACT, { luis: "signed" }));
    const { user, change, openAgain } = start([CONTRACT, MINUTES], { lookAgain });
    openAgain.mockResolvedValueOnce(sharedOf(CONTRACT, { luis: "signing" }));
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    const open = await menu(user);
    await user.click(open.getByRole("menuitem", { name: /^Acta/ }));
    await tab("Acta.pdf");
    openAgain.mockClear();

    await change([{ ...CONTRACT, news: true }, MINUTES]);
    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS));
    expect(lookAgain).toHaveBeenCalledOnce();
    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));
    await settle();

    expect(openAgain).not.toHaveBeenCalled();
  });
});

describe("the joint signings in the native titlebar of Linux", () => {
  const onLinux = async (known: readonly RememberedRound[]) => {
    const titlebar = inMemoryNativeTitlebar();
    const started = start(known, {}, { titlebar });
    await waitFor(() => expect(titlebar.latest?.openEntries?.rounds).toHaveLength(known.length));
    return { ...started, titlebar };
  };

  it("are the same rows, in the same order", async () => {
    const ownAnnex = { ...ANNEX, yours: true };
    const { titlebar } = await onLinux([MINUTES, { ...CONTRACT, news: true }, ownAnnex]);

    const plain = { awaitsYou: false, news: false, dimmed: false, removable: true };
    expect(titlebar.latest?.openEntries?.rounds).toEqual([
      { ...plain, id: MINUTES.id, name: "Acta.pdf", status: "Falta tu firma", awaitsYou: true },
      {
        ...plain,
        id: CONTRACT.id,
        name: "Contrato.pdf",
        status: "Faltan 2 firmas",
        news: true,
        removable: false,
      },
      { ...plain, id: ANNEX.id, name: "Anexo.pdf", status: "Ya no se comparte", dimmed: true },
    ]);
  });

  it("open and are removed from there", async () => {
    const { titlebar, forget } = await onLinux([MINUTES]);

    act(() => titlebar.press({ action: "openRound", id: MINUTES.id }));
    expect(await tab("Acta.pdf")).toBeInTheDocument();
    await act(async () => titlebar.press({ action: "removeRound", id: MINUTES.id }));

    expect(forget).toHaveBeenCalledExactlyOnceWith(MINUTES.id);
    expect(screen.queryByRole("tab", { name: "Acta.pdf" })).not.toBeInTheDocument();
    await waitFor(() => expect(titlebar.latest?.openEntries?.rounds).toEqual([]));
  });
});
