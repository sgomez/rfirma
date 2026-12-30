import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { inMemoryDocumentDrops } from "./documents/drops";
import { inMemoryRecents } from "./documents/recents";
import {
  inMemoryRounds,
  type RoundParticipant,
  type RoundSigner,
  type RoundSigningResult,
  type RoundSigningStep,
  type RoundsBackend,
  type SharedRound,
} from "./rounds/round";
import { CONTRACT, column, openShared } from "./rounds/testing/harness";
import { aRememberedRound } from "./rounds/testing/remembered";
import { LOOK_AGAIN_MS } from "./rounds/useRoundsInHand";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { inMemoryWindowClosing } from "./shell/windowClosing";
import type { Certificate } from "./signing/certificate";
import type { SigningOrder } from "./signing/flow";
import { inMemoryMassSigning } from "./signing/massSigning";
import { aMassSigningRow } from "./signing/testing/fixtures";
import { previousSignatureOf, reportOf } from "./signing/testing/harness";
import { DEFAULT_VISIBLE_SIGNATURE } from "./signing/visibleSignature";
import { aCertificate, document, openPdf, pdfsOf, renderApp, row } from "./testing/harness";

const [MARTA, ANA_RUIZ, ANA_FERRER, LUIS] = [0, 1, 2, 3];
const TODAY = new Date();
TODAY.setHours(10, 32, 0, 0);

const people = (states: Partial<Record<number, RoundSigner["state"]>>): SharedRound["signers"] =>
  CONTRACT.signers.map((each, position) => ({ ...each, state: states[position] ?? "pending" }));

/** Han firmado quien organiza y Luis, y nadie está firmando. */
const ROUND: SharedRound = {
  ...CONTRACT,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed" }),
};
const BUSY: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signing" }),
};
const FERRER_SIGNED: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed", [ANA_FERRER]: "signed" }),
};
const RUIZ_SIGNED: SharedRound = {
  ...ROUND,
  signers: people({ [MARTA]: "signed", [LUIS]: "signed", [ANA_RUIZ]: "signed" }).map(
    (each, position) => (position === ANA_RUIZ ? { ...each, signature: 0 } : each),
  ),
  signatures: reportOf([
    previousSignatureOf({
      name: "RUIZ GIL ANA",
      signingDate: { kind: "declared", at: TODAY.toISOString() },
    }),
  ]),
};
const AS_RUIZ: RoundParticipant = { signer: ANA_RUIZ, signed: false };

const mine: Certificate = { ...aCertificate, remembered: true };
const other: Certificate = { ...aCertificate, id: "otro", holderName: "FERRER GIL ANA" };

type Options = Parameters<typeof renderApp>[0];

function start(overrides: Partial<RoundsBackend> = {}, options: Options = {}) {
  const user = userEvent.setup();
  const pdfs = pdfsOf({ "Contrato.pdf": 4, "otro.pdf": 2 });
  const read = vi.spyOn(pdfs, "open");
  const windowClosing = inMemoryWindowClosing();
  const participant = vi.fn<RoundsBackend["participant"]>(async (_id, _certificate, chosen) =>
    chosen === null ? AS_RUIZ : { signer: chosen, signed: false },
  );
  renderApp({
    rounds: inMemoryRounds({ open: async () => ROUND, participant, ...overrides }),
    certificates: { list: async () => [mine, other] },
    pdfs,
    windowClosing,
    initialSignature: { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true },
    ...options,
  });
  return { user, read, windowClosing, participant };
}

/** Quien contesta que es Ana Ruiz y, una vez firmado, que ya ha firmado. */
const signingOnce = () =>
  vi
    .fn<RoundsBackend["participant"]>()
    .mockResolvedValueOnce(AS_RUIZ)
    .mockResolvedValue({ signer: ANA_RUIZ, signed: true });

/** Una firma que la prueba lleva paso a paso. */
function aSigning() {
  let step: (step: RoundSigningStep) => void = () => {};
  let finish: (result: RoundSigningResult) => void = () => {};
  let fail: (thrown: unknown) => void = () => {};
  const sign = vi.fn(
    (_order: SigningOrder, _signer: number, onStep: (step: RoundSigningStep) => void) => {
      step = onStep;
      return new Promise<RoundSigningResult>((resolve, reject) => {
        finish = resolve;
        fail = reject;
      });
    },
  );
  return {
    sign,
    step: (next: RoundSigningStep) => act(() => step(next)),
    finish: (outcome: RoundSigningResult["outcome"], round = ROUND) =>
      act(async () => finish({ outcome, round })),
    fail: (situation: string) => act(async () => fail({ situation, detail: "x" })),
  };
}

const failure = (situation: string) => ({ situation, detail: "x" });
const signButton = () => screen.findByRole("button", { name: "Firmar" });
const readyToSign = async () => {
  const button = await signButton();
  await waitFor(() => expect(button).toBeEnabled());
  return button;
};
const rowOf = async (name: string) => {
  const row = within(await column())
    .getAllByRole("listitem")
    .find((each) => each.textContent?.startsWith(name));
  if (row === undefined) throw new Error(`no hay fila de ${name}`);
  return row;
};

async function pressSign(user: UserEvent) {
  await openShared(user);
  await user.click(await readyToSign());
}

afterEach(() => {
  vi.useRealTimers();
});

describe("who the person is", () => {
  it("proposes them from the certificate chosen, in their own row", async () => {
    const { user, participant } = start();

    await openShared(user);

    await readyToSign();
    expect(await rowOf("Ana Ruiz (tú)")).toBeInTheDocument();
    expect(participant).toHaveBeenCalledWith("contrato", mine.id, null);
    expect(within(await column()).getAllByRole("button")).toHaveLength(1);
  });

  it("asks after «No soy yo», and does not sign until they choose", async () => {
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user, participant } = start({ sign });
    await openShared(user);
    await readyToSign();

    await user.click(within(await column()).getByRole("button", { name: "No soy yo" }));

    expect(within(await column()).getByText("¿Quién eres?")).toBeInTheDocument();
    expect(await signButton()).toBeDisabled();
    const choices = within(await column()).getAllByRole("button");
    expect(choices.map((each) => each.textContent)).toEqual([
      "Ana RuizSin firmar",
      "Ana FerrerSin firmar",
    ]);

    await user.click(choices[1] as HTMLElement);

    expect(await rowOf("Ana Ferrer (tú)")).toBeInTheDocument();
    await waitFor(() =>
      expect(participant).toHaveBeenLastCalledWith("contrato", mine.id, ANA_FERRER),
    );
    await user.click(await readyToSign());
    expect(sign.mock.lastCall?.[1]).toBe(ANA_FERRER);
  });

  it("asks when nobody or several people fit, also with repeated names", async () => {
    const twins = {
      ...ROUND,
      signers: ROUND.signers.map((each, position) =>
        position === ANA_FERRER ? { ...each, name: "Ana Ruiz" } : each,
      ),
    };
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user } = start({
      open: async () => twins,
      participant: async (_id, _certificate, chosen) => ({ signer: chosen, signed: false }),
      sign,
    });
    await openShared(user);

    expect(await screen.findByText("¿Quién eres?")).toBeInTheDocument();
    expect(await signButton()).toBeDisabled();
    const [, second] = within(await column()).getAllByRole("button", { name: /^Ana Ruiz/ });
    await user.click(second as HTMLElement);
    await user.click(await readyToSign());

    expect(sign.mock.lastCall?.[1]).toBe(ANA_FERRER);
  });

  it("does not ask while there is no certificate to go by", async () => {
    const { user } = start({}, { certificates: { list: async () => [other] } });
    await openShared(user);

    expect(await signButton()).toBeDisabled();
    expect(screen.queryByText("¿Quién eres?")).not.toBeInTheDocument();
  });

  it("opens as signed with a certificate that has already signed", async () => {
    const { user } = start({
      open: async () => RUIZ_SIGNED,
      participant: async () => ({ signer: ANA_RUIZ, signed: true }),
    });
    await openShared(user);

    expect(await screen.findByText("Firmado a las 10:32")).toBeInTheDocument();
    expect(await rowOf("Ana Ruiz (tú)")).toHaveTextContent("Firmado, 10:32");
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "No soy yo" })).not.toBeInTheDocument();
  });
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
    expect(within(waiting).getByText("Esperando turno…")).toBeInTheDocument();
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

  it("asks again who they are if it is no longer known", async () => {
    const signing = aSigning();
    const { user } = start({ sign: signing.sign });
    await pressSign(user);

    await signing.fail("roundWhoIsSigning");

    expect(await screen.findByText("¿Quién eres?")).toBeInTheDocument();
  });
});

describe("someone else signing", () => {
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
    await act(async () => tell(listed, []));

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
      { participant: async () => ({ signer: ANA_RUIZ, signed: found }) },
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
    const signing = aSigning();
    let change: Parameters<RoundsBackend["onChanged"]>[0] = () => {};
    const { user } = start({
      sign: signing.sign,
      onChanged: (listener) => {
        change = listener;
        return () => {};
      },
    });
    await pressSign(user);

    act(() => change([], [{ id: "acta", documentName: "Acta.pdf", name: "Luis Peña" }]));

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
