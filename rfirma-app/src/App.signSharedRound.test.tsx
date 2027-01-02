import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { inMemoryDocumentDrops } from "./documents/drops";
import { inMemoryRecents } from "./documents/recents";
import { inMemoryRounds, type RoundsBackend } from "./rounds/round";
import { column, openShared } from "./rounds/testing/harness";
import { aRememberedRound } from "./rounds/testing/remembered";
import {
  ANA_FERRER,
  ANA_RUIZ,
  AS_RUIZ,
  aSigning,
  BUSY,
  FERRER_SIGNED,
  failure,
  LUIS,
  likeTheBackend,
  MARTA,
  mine,
  names,
  noQuestion,
  people,
  pressSign,
  ROUND,
  RUIZ_SIGNED,
  readyToSign,
  rowOf,
  sayWho,
  signButton,
  signingOnce,
  start,
  whoAreYou,
} from "./rounds/testing/signing";
import { LOOK_AGAIN_MS } from "./rounds/useRoundsInHand";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { DEFAULT_VISIBLE_SIGNATURE } from "./signing/visibleSignature";
import { document, openPdf, pdfsOf, renderApp, row } from "./testing/harness";

afterEach(() => {
  vi.useRealTimers();
});

describe("signing a shared document", () => {
  it("offers the usual panel, without where to save it and with the visible signature", async () => {
    const compose = vi.fn(async () => ({
      ok: false as const,
      failure: { situation: "documentUnreadable" as const, detail: "x" },
    }));
    const { user } = start({}, { roundStamps: { compose } });
    await openShared(user);
    await readyToSign();

    expect(screen.queryByText("Guardar en")).not.toBeInTheDocument();
    expect(await screen.findByRole("application")).toBeInTheDocument();
    await waitFor(() =>
      expect(compose).toHaveBeenCalledWith(expect.objectContaining({ document: "contrato" })),
    );
  });

  it("goes through the turn, the signature and the sending, and only then says signed", async () => {
    const signing = aSigning();
    const { user, read } = start({ sign: signing.sign, participant: signingOnce() });
    await pressSign(user);

    const [order, signer] = signing.sign.mock.calls[0] ?? [];
    expect(order).toMatchObject({ document: "contrato", certificate: mine.id });
    expect(order?.placement).not.toBeNull();
    expect(signer).toBe(ANA_RUIZ);
    const waiting = await column();
    expect(within(waiting).getByText("Preparando la firma…")).toBeInTheDocument();
    expect(within(waiting).getByText("Unos 15 segundos")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Firmando…" })).toBeDisabled();
    expect(screen.queryByRole("application")).not.toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    signing.step("signing");
    expect(within(waiting).getByRole("status")).toHaveTextContent("Firmando…");
    expect(within(waiting).queryByRole("button", { name: "Cancelar" })).not.toBeInTheDocument();
    signing.step("sending");
    expect(within(waiting).getByText("Enviando la firma…")).toBeInTheDocument();
    expect(screen.queryByText(/^Firmado a las/)).not.toBeInTheDocument();
    const reads = read.mock.calls.length;

    await signing.finish("signed", RUIZ_SIGNED);

    expect(screen.getByText("Firmado a las 10:32")).toBeInTheDocument();
    expect(within(await column()).getByText("3 de 4 firmas")).toBeInTheDocument();
    await waitFor(() => expect(read.mock.calls.length).toBeGreaterThan(reads));
  });

  it("cancels the wait and waits for the turn to be free", async () => {
    const signing = aSigning();
    const cancelSigning = vi.fn(async () => {});
    const { user } = start({ sign: signing.sign, cancelSigning });
    await pressSign(user);

    await user.click(within(await column()).getByRole("button", { name: "Cancelar" }));

    expect(cancelSigning).toHaveBeenCalledExactlyOnceWith("contrato");
    expect(within(await column()).getByRole("button", { name: "Cancelando…" })).toBeDisabled();
    await signing.finish("cancelled");
    expect(await readyToSign()).toBeInTheDocument();
    expect(within(await column()).queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("says nothing when the PIN is closed", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);
    signing.step("signing");

    await signing.fail("userCancelled");

    await readyToSign();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("tells any other failure in the panel, and tries again from there", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign }, { initialSignature: DEFAULT_VISIBLE_SIGNATURE });
    await pressSign(user);

    await signing.fail("incorrectPin");

    expect(screen.getByText("El PIN no es correcto")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(signing.sign).toHaveBeenCalledTimes(2);
    await signing.fail("incorrectPin");
    await user.click(screen.getByRole("button", { name: "Volver" }));
    await readyToSign();
  });

  it("says that it can no longer be signed when the link stops working meanwhile", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    await signing.fail("roundLinkGone");

    expect(within(await column()).getByText("Ya no se comparte")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Ya no se puede firmar");
  });

  it("asks again who they are if it is no longer known, among those left now", async () => {
    const signing = aSigning();
    const all = { ...ROUND, signers: people({ [MARTA]: "signed" }) };
    const fewer = { ...ROUND, signers: people({ [MARTA]: "signed", [ANA_RUIZ]: "signed" }) };
    const lookAgain = vi.fn(async () => fewer);
    const { user } = start({ open: async () => all, sign: signing.sign, lookAgain });
    await pressSign(user);

    await signing.fail("roundWhoIsSigning");

    expect(await whoAreYou()).toHaveTextContent("Elige tu nombre");
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    await user.click(await whoAreYou());
    await waitFor(() => expect(names()).toEqual(["Ana Ferrer", "Luis Peña"]));
  });

  it("does not ask again when they turn out to be the only one left", async () => {
    const signing = aSigning();
    let now = ROUND;
    const { user } = start({
      sign: signing.sign,
      participant: likeTheBackend(() => now),
      lookAgain: async () => {
        now = FERRER_SIGNED;
        return now;
      },
    });
    await openShared(user);
    await sayWho(user, "Ana Ferrer");
    await user.click(await readyToSign());

    await signing.fail("roundWhoIsSigning");

    await user.click(await readyToSign());
    expect(noQuestion()).toBe(true);
    expect(signing.sign.mock.lastCall?.[1]).toBe(ANA_RUIZ);
  });
});

describe("someone else signing", () => {
  it("lets them say who they are meanwhile, and tells they can sign above it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user } = start({
      open: async () => BUSY,
      lookAgain: async () => ROUND,
      participant: likeTheBackend(() => BUSY),
    });
    await openShared(user);
    expect(await screen.findByText("Luis Peña está firmando")).toBeInTheDocument();

    await user.click(await whoAreYou());
    expect(names()).toEqual(["Ana Ruiz", "Ana Ferrer"]);
    await user.click(screen.getByRole("option", { name: "Ana Ruiz" }));

    expect(await signButton()).toBeDisabled();
    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS + 100));
    const notice = await screen.findByText("Ya puedes firmar");
    const order = notice.compareDocumentPosition(await whoAreYou());
    expect(order & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await readyToSign();
  });

  it("says who and does not let sign when it is the only signature left", async () => {
    const last = {
      ...BUSY,
      signers: people({
        [MARTA]: "signed",
        [ANA_FERRER]: "signed",
        [LUIS]: "signed",
        [ANA_RUIZ]: "signing",
      }),
    };
    const { user } = start({ open: async () => last, participant: likeTheBackend(() => last) });
    await openShared(user);

    expect(await rowOf("Ana Ruiz (tú)")).toBeInTheDocument();
    expect(screen.getByText("Ana Ruiz está firmando")).toBeInTheDocument();
    expect(await signButton()).toBeDisabled();
    expect(noQuestion()).toBe(true);
  });

  it("says who, does not let sign, and tells when they finish", async () => {
    const lookAgain = vi
      .fn<RoundsBackend["lookAgain"]>()
      .mockResolvedValueOnce(BUSY)
      .mockRejectedValueOnce(failure("driveUnreachable"))
      .mockResolvedValue(ROUND);
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user, read } = start({ open: async () => BUSY, lookAgain });
    await openShared(user);

    expect(await screen.findByText("Luis Peña está firmando")).toBeInTheDocument();
    expect(screen.getByText("Te avisamos en cuanto termine.")).toBeInTheDocument();
    expect(await signButton()).toBeDisabled();
    const reads = read.mock.calls.length;

    await act(() => vi.advanceTimersByTimeAsync(2 * LOOK_AGAIN_MS + 100));
    expect(screen.getByText("Luis Peña está firmando")).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS));

    expect(await screen.findByText("Ya puedes firmar")).toBeInTheDocument();
    expect(screen.queryByText("Luis Peña está firmando")).not.toBeInTheDocument();
    expect(read.mock.calls.length).toBeGreaterThan(reads);
    await readyToSign();
    const looks = lookAgain.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(3 * LOOK_AGAIN_MS));
    expect(lookAgain).toHaveBeenCalledTimes(looks);
  });

  it("tells they have finished also when the list brings the news", async () => {
    const news = { ...aRememberedRound("Contrato.pdf", { id: "contrato" }), news: true };
    let tell: Parameters<RoundsBackend["onChanged"]>[0] = () => {};
    let listed: (typeof news)[] = [];
    const { user } = start({
      open: async () => BUSY,
      openAgain: async () => ROUND,
      list: async () => listed,
      onChanged: (listener) => {
        const before = tell;
        tell = (...change) => {
          before(...change);
          listener(...change);
        };
        return () => {};
      },
    });
    await openShared(user);
    expect(await screen.findByText("Luis Peña está firmando")).toBeInTheDocument();

    listed = [news];
    await act(async () => tell(listed, [], []));

    expect(await screen.findByText("Ya puedes firmar")).toBeInTheDocument();
    await readyToSign();
  });

  it("is found out on pressing «Firmar»", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    await signing.finish("someoneElseIsSigning", BUSY);

    expect(screen.getByText("Luis Peña está firmando")).toBeInTheDocument();
    expect(await signButton()).toBeDisabled();
  });
});

describe("a signature that does not get there", () => {
  it.each([
    ["Has tardado más de 10 minutos y Ana Ferrer ha firmado antes.", FERRER_SIGNED],
    ["Has tardado más de 10 minutos.", ROUND],
  ])("has to be repeated: %s", async (why, round) => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    await signing.finish("notCounted", round);

    expect(screen.getByText("Tienes que volver a firmar")).toBeInTheDocument();
    expect(screen.getByText(why)).toBeInTheDocument();
    await user.click(await readyToSign());
    expect(signing.sign).toHaveBeenCalledTimes(2);
    expect(screen.queryByText("Tienes que volver a firmar")).not.toBeInTheDocument();
  });

  it("was not signed without a connection before signing", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    await signing.fail("driveUnreachable");

    const notice = screen.getByRole("alert");
    expect(notice).toHaveTextContent("Sin conexión");
    expect(notice).toHaveTextContent("No se ha firmado.");
    await readyToSign();
  });

  async function inDoubt(
    checkSignature: RoundsBackend["checkSignature"],
    overrides: Partial<RoundsBackend> = {},
  ) {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign, checkSignature, ...overrides });
    await pressSign(user);
    signing.step("sending");
    await signing.finish("unknown");
    expect(screen.getByText("No sabemos si tu firma ha llegado.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    expect(screen.queryByText(/^Firmado a las/)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Comprobar" }));
    return user;
  }

  it("is signed when the check finds it", async () => {
    let found = false;
    await inDoubt(
      async () => {
        found = true;
        return { outcome: "signed", round: RUIZ_SIGNED };
      },
      { participant: async () => ({ signer: ANA_RUIZ, signs: true, signed: found }) },
    );

    expect(await screen.findByText("Firmado a las 10:32")).toBeInTheDocument();
  });

  it("has to be repeated when the check does not find it", async () => {
    await inDoubt(async () => ({ outcome: "notCounted", round: ROUND }));

    expect(await screen.findByText("Tienes que volver a firmar")).toBeInTheDocument();
    expect(screen.getByText("Tu firma no ha llegado.")).toBeInTheDocument();
  });

  it("is still not known while the check has no connection", async () => {
    const checkSignature = vi.fn(async () => Promise.reject(failure("driveUnreachable")));
    const user = await inDoubt(checkSignature);

    expect(await screen.findByText("No sabemos si tu firma ha llegado.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Comprobar" }));
    expect(checkSignature).toHaveBeenCalledTimes(2);
  });
});

describe("closing in the middle of a signature", () => {
  const closeTab = (user: UserEvent) =>
    user.click(screen.getByRole("button", { name: "Cerrar Contrato.pdf" }));
  const tab = () => screen.queryByRole("tab", { name: "Contrato.pdf" });

  it("asks before closing the tab, frees the turn and then closes", async () => {
    const signing = aSigning();
    const cancelSigning = vi.fn(async () => {});
    const { user } = start({ sign: signing.sign, cancelSigning });
    await pressSign(user);

    await closeTab(user);
    await user.click(screen.getByRole("button", { name: "Seguir firmando" }));
    expect(cancelSigning).not.toHaveBeenCalled();
    await closeTab(user);
    await user.click(screen.getByRole("button", { name: "Cancelar y cerrar" }));

    expect(cancelSigning).toHaveBeenCalledExactlyOnceWith("contrato");
    expect(tab()).toBeInTheDocument();
    await signing.finish("cancelled");
    expect(tab()).not.toBeInTheDocument();
  });

  it("vetoes closing the window, and closes it when the signature has got there", async () => {
    const signing = aSigning();
    const cancelSigning = vi.fn(async () => {});
    const { user, windowClosing } = start({ sign: signing.sign, cancelSigning });
    await pressSign(user);
    signing.step("sending");

    act(() => expect(windowClosing.request()).toBe(true));
    await user.click(screen.getByRole("button", { name: "Cerrar al terminar" }));
    expect(windowClosing.closed).toBe(0);
    await signing.finish("signed", RUIZ_SIGNED);

    expect(windowClosing.closed).toBe(1);
    expect(cancelSigning).not.toHaveBeenCalled();
  });

  it("does not close over a signature that does not count or that nobody knows about", async () => {
    const signing = aSigning();
    const { user, windowClosing } = start({ sign: signing.sign });
    await pressSign(user);
    signing.step("sending");
    act(() => void windowClosing.request());
    await user.click(screen.getByRole("button", { name: "Cerrar al terminar" }));

    await signing.finish("unknown");

    expect(windowClosing.closed).toBe(0);
    expect(screen.getByRole("button", { name: "Comprobar" })).toBeInTheDocument();
    act(() => expect(windowClosing.request()).toBe(false));
  });

  it("takes the question away when the signature ends by itself", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);
    await closeTab(user);

    await signing.finish("signed", RUIZ_SIGNED);

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(tab()).toBeInTheDocument();
  });

  it("closes without asking when nothing is being signed", async () => {
    const { user } = start();
    await openShared(user);

    await closeTab(user);

    expect(tab()).not.toBeInTheDocument();
  });

  it("does not leave its document for another one meanwhile", async () => {
    const signing = aSigning();
    const { user } = start(
      { sign: signing.sign },
      { documents: [document("otro.pdf"), document("tercero.pdf")] },
    );
    await openPdf(user);
    await pressSign(user);

    expect(screen.getByRole("tab", { name: "otro.pdf" })).toBeDisabled();
    await user.keyboard("{Control>}o{/Control}");
    expect(screen.queryByRole("tab", { name: "tercero.pdf" })).not.toBeInTheDocument();
    await signing.finish("cancelled");
    expect(screen.getByRole("tab", { name: "otro.pdf" })).toBeEnabled();
  });
});

describe("while a shared document is being signed", () => {
  const inFront = () => screen.getByRole("tab", { selected: true });
  const aFolder = () =>
    inMemoryMassSigning({ dropped: [aMassSigningRow("Uno.pdf"), aMassSigningRow("Dos.pdf")] });

  it("opens nothing else from the menu", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    expect(screen.getByRole("button", { name: "Abrir" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Más formas de abrir" })).toBeDisabled();
    await signing.finish("cancelled");
    expect(screen.getByRole("button", { name: "Abrir" })).toBeEnabled();
  });

  it("opens no recent and no folder from the native titlebar", async () => {
    const signing = aSigning();
    const titlebar = inMemoryNativeTitlebar();
    const user = userEvent.setup();
    const massSigning = aFolder();
    const chooseFolder = vi.spyOn(massSigning, "chooseFolder");
    renderApp({
      rounds: inMemoryRounds({
        open: async () => ROUND,
        participant: async () => AS_RUIZ,
        sign: signing.sign,
      }),
      certificates: { list: async () => [mine] },
      pdfs: pdfsOf({ "Contrato.pdf": 4, "otro.pdf": 2 }),
      recents: inMemoryRecents([row("otro.pdf")]),
      massSigning,
      titlebar,
    });
    await waitFor(() => expect(titlebar.latest?.recents).toHaveLength(1));
    act(() => titlebar.press({ action: "openLink" }));
    await user.click(await screen.findByRole("textbox", { name: /^Pega/ }));
    await user.paste("rfirma://ronda/abc#def");
    await user.click(await readyToSign());

    await act(async () => titlebar.press({ action: "recent", path: "id-otro.pdf" }));
    await act(async () => titlebar.press({ action: "massSigningFolder" }));

    expect(chooseFolder).not.toHaveBeenCalled();
    expect(screen.getAllByRole("tab")).toHaveLength(1);
    expect(inFront()).toHaveTextContent("Contrato.pdf");
  });

  it("leaves what is dropped behind, a PDF or a folder", async () => {
    const signing = aSigning();
    const drops = inMemoryDocumentDrops(null);
    const massSigning = aFolder();
    const { user } = start({ sign: signing.sign }, { drops, massSigning });
    await pressSign(user);

    act(() =>
      drops.drop({
        document: document("otro.pdf"),
        alsoEntering: [],
        failure: null,
        discarded: 0,
      }),
    );
    expect(await screen.findByRole("tab", { name: "otro.pdf" })).toBeDisabled();
    act(() => massSigning.drop());
    expect(await screen.findByRole("tab", { name: "2 documentos" })).toBeDisabled();

    expect(inFront()).toHaveTextContent("Contrato.pdf");
    expect(signing.sign).toHaveBeenCalledOnce();
  });

  it("tells that someone signed another one without offering to go there", async () => {
    const ACTA = aRememberedRound("Acta.pdf");
    const signing = aSigning();
    let change: Parameters<RoundsBackend["onChanged"]>[0] = () => {};
    const { user } = start({
      list: async () => [ACTA],
      sign: signing.sign,
      onChanged: (listener) => {
        change = listener;
        return () => {};
      },
    });
    await pressSign(user);

    act(() => change([ACTA], [{ id: ACTA.id, documentName: "Acta.pdf", name: "Luis Peña" }], []));

    expect(await screen.findByText("Luis Peña ha firmado Acta.pdf")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ver" })).not.toBeInTheDocument();
    await signing.finish("cancelled");
    expect(screen.getByRole("button", { name: "Ver" })).toBeInTheDocument();
  });

  it("keeps its tab when the activity is forgotten", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign }, { documents: [document("otro.pdf")] });
    await openPdf(user);
    await pressSign(user);

    await user.click(screen.getByRole("button", { name: "Menú" }));
    await user.click(screen.getByRole("menuitem", { name: "Preferencias…" }));
    await user.click(await screen.findByRole("switch", { name: /Recordar mi actividad/ }));
    await user.click(screen.getByRole("button", { name: "Borrar y apagar" }));
    await user.click(screen.getByRole("button", { name: "Cerrar" }));

    expect(await screen.findByRole("tab", { name: "Contrato.pdf" })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "otro.pdf" })).not.toBeInTheDocument();
    await signing.finish("unknown");
    expect(await screen.findByRole("button", { name: "Comprobar" })).toBeInTheDocument();
  });
});

it("forgets the doubt about a signature with the document taken off the list", async () => {
  const signing = aSigning();
  const listed = aRememberedRound("Contrato.pdf", { id: "contrato", status: "awaitsYou" });
  const { user } = start({ sign: signing.sign, list: async () => [listed] });
  await pressSign(user);
  await signing.finish("unknown");
  expect(await screen.findByRole("button", { name: "Comprobar" })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Más formas de abrir" }));
  await user.click(screen.getByRole("menuitem", { name: "Quitar Contrato.pdf de la lista" }));
  await waitFor(() => expect(screen.queryByRole("tab")).not.toBeInTheDocument());

  await openShared(user);

  expect(await readyToSign()).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Comprobar" })).not.toBeInTheDocument();
});
