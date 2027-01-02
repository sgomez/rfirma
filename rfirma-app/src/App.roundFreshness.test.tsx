import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  type CheckedRound,
  type CheckOutcome,
  type CompletedRound,
  inMemoryRounds,
  type RememberedRound,
  type RoundsBackend,
  type SharedRound,
  type SomeoneSigned,
} from "./rounds/round";
import { CONTRACT, column, openShared } from "./rounds/testing/harness";
import { aRememberedRound } from "./rounds/testing/remembered";
import { aSigning, BUSY, LUIS, MARTA, mine, people, ROUND } from "./rounds/testing/signing";
import { document, openPdf, pdfsOf, renderApp } from "./testing/harness";

const LISTED = aRememberedRound("Contrato.pdf", { id: CONTRACT.id, missing: 2 });
const MINUTES = aRememberedRound("Acta.pdf");
const LUIS_LEFT: SharedRound = { ...ROUND, signers: people({ [MARTA]: "signed" }) };
const FULL: SharedRound = {
  ...ROUND,
  signers: ROUND.signers.map((each) => ({ ...each, state: "signed" })),
};

const UPDATE = "Actualizar";

type Told = readonly CheckedRound[];

function listeners<T extends unknown[]>() {
  const all = new Set<(...told: T) => void>();
  return {
    on: (listener: (...told: T) => void) => {
      all.add(listener);
      return () => all.delete(listener);
    },
    tell: (...told: T) => {
      for (const listener of all) listener(...told);
    },
  };
}

/** La ventana a las 11:04, con un backend que cuenta sus consultas como el de verdad. */
function start({
  round = ROUND,
  listed = [LISTED],
  overrides = {},
}: {
  round?: SharedRound;
  listed?: readonly RememberedRound[];
  overrides?: Partial<RoundsBackend>;
} = {}) {
  let now = new Date(2026, 0, 3, 11, 4);
  let outcome: CheckOutcome = "checked";
  let remembered = listed;
  let found: readonly RememberedRound[] | null = null;
  const checking = listeners<[]>();
  const checked = listeners<[Told]>();
  const changed =
    listeners<[readonly RememberedRound[], readonly SomeoneSigned[], readonly CompletedRound[]]>();
  const toldNow = (): Told => remembered.map(({ id }) => ({ id, outcome }));
  const check = vi.fn<RoundsBackend["check"]>(async () => {
    checking.tell();
    if (found !== null) {
      remembered = found;
      found = null;
      changed.tell(remembered, [], []);
    }
    const told = toldNow();
    checked.tell(told);
    return told;
  });
  const user = userEvent.setup();
  renderApp({
    clock: () => now,
    rounds: inMemoryRounds({
      list: async () => remembered,
      open: async () => round,
      openAgain: async (id) =>
        id === MINUTES.id ? { ...round, id, documentName: MINUTES.documentName } : round,
      onChecking: checking.on,
      onChecked: checked.on,
      onChanged: changed.on,
      check,
      ...overrides,
    }),
    certificates: { list: async () => [mine] },
    pdfs: pdfsOf({ "Contrato.pdf": 4, "Acta.pdf": 1, "otro.pdf": 2 }),
    documents: [document("otro.pdf")],
  });
  // La de abrir la ventana tiene sus propias pruebas.
  check.mockClear();
  return {
    user,
    check,
    clockAt: (hours: number, minutes: number, seconds = 0, day = 3) => {
      now = new Date(2026, 0, day, hours, minutes, seconds);
    },
    goes: (next: CheckOutcome) => {
      outcome = next;
    },
    /** Lo que ha cambiado cuando se haga la próxima consulta. */
    willFind: (rounds: readonly RememberedRound[]) => {
      found = rounds;
    },
    /** La consulta que hace el backend cada cinco minutos. */
    interval: () =>
      act(async () => {
        checking.tell();
        checked.tell(toldNow());
      }),
    change: (rounds: readonly RememberedRound[], signed: readonly SomeoneSigned[] = []) =>
      act(async () => {
        remembered = rounds;
        changed.tell(rounds, signed, []);
      }),
  };
}

const comeBack = () => act(async () => void window.dispatchEvent(new Event("focus")));
const update = async (user: UserEvent) =>
  user.click(await screen.findByRole("button", { name: UPDATE }));
const noUpdate = () => expect(screen.queryByRole("button", { name: UPDATE })).toBeNull();
const offline = { situation: "driveUnreachable", detail: "x" };

describe("opening the window", () => {
  it("checks once, and not again on getting the focus right after", async () => {
    const check = vi.fn(async (): Promise<Told> => []);
    const { clockAt } = start({ overrides: { check } });
    expect(check).toHaveBeenCalledOnce();
    clockAt(11, 4, 20);

    await comeBack();

    expect(check).toHaveBeenCalledOnce();
  });

  it("shows the list as it was if the check fails, and checks again on coming back later", async () => {
    const check = vi.fn<RoundsBackend["check"]>().mockRejectedValue(offline);
    const { clockAt } = start({ overrides: { check } });
    expect(await screen.findByText("Contrato.pdf")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
    clockAt(11, 10);

    await comeBack();

    expect(check).toHaveBeenCalledTimes(2);
  });
});

describe("coming back to the window", () => {
  it("checks every joint signing, and only sets the time", async () => {
    const { user, check, clockAt } = start();
    await openShared(user);
    expect(await column()).toHaveTextContent("Actualizado a las 11:04");
    clockAt(11, 9);

    await comeBack();

    expect(check).toHaveBeenCalledOnce();
    expect(await column()).toHaveTextContent("Actualizado a las 11:09");
    expect(within(await column()).queryByRole("status")).toBeNull();
  });

  it("checks once if one comes back twice in 30 seconds", async () => {
    const { check, clockAt } = start();
    clockAt(11, 10, 0);
    await comeBack();
    clockAt(11, 10, 29);
    await comeBack();
    expect(check).toHaveBeenCalledOnce();

    clockAt(11, 10, 30);
    await comeBack();

    expect(check).toHaveBeenCalledTimes(2);
  });

  it("does not check right after the one of every five minutes", async () => {
    const { check, clockAt, interval } = start();
    clockAt(11, 10, 0);
    await interval();
    clockAt(11, 10, 20);

    await comeBack();

    expect(check).not.toHaveBeenCalled();
  });

  it("counts the 30 seconds from the start of the one in progress, not from joining it", async () => {
    const joined = vi.fn(async (): Promise<Told> => [{ id: LISTED.id, outcome: "checked" }]);
    const { user, clockAt, interval } = start({ overrides: { check: joined } });
    await openShared(user);
    joined.mockClear();
    clockAt(11, 10, 0);
    await interval();
    clockAt(11, 10, 20);
    await update(user);
    expect(joined).toHaveBeenCalledOnce();
    clockAt(11, 10, 35);

    await comeBack();

    expect(joined).toHaveBeenCalledTimes(2);
  });

  it("says nothing without a connection, and keeps the time", async () => {
    const { user, clockAt, goes } = start();
    await openShared(user);
    clockAt(11, 9);
    goes("offline");

    await comeBack();

    expect(await column()).toHaveTextContent("Actualizado a las 11:04");
    expect(await column()).not.toHaveTextContent("Sin conexión");
  });

  it("says the day too when the time is not of today", async () => {
    const { user, clockAt, goes } = start();
    await openShared(user);
    clockAt(9, 0, 0, 4);
    goes("offline");

    await comeBack();

    expect(await column()).toHaveTextContent("Actualizado el 3 ene a las 11:04");
  });
});

describe("«Actualizar»", () => {
  it.each([
    ["who organizes it", true],
    ["a guest", false],
  ])("is seen by %s", async (_, yours) => {
    const { user } = start({ listed: [{ ...LISTED, yours }] });
    await openShared(user);

    expect(await column()).toHaveTextContent("Actualizado a las 11:04");
    expect(within(await column()).getByRole("button", { name: UPDATE })).toBeInTheDocument();
  });

  it("always checks, and says it is on it and when it was", async () => {
    let finish: (told: Told) => void = () => {};
    const check = vi.fn(() => new Promise<Told>((resolve) => (finish = resolve)));
    const { user, clockAt } = start({ overrides: { check } });
    await openShared(user);
    check.mockClear();
    clockAt(11, 4, 5);

    await update(user);

    expect(check).toHaveBeenCalledOnce();
    expect(within(await column()).getByRole("status")).toHaveTextContent(/^Actualizando…$/);
    noUpdate();
    clockAt(11, 5);
    await act(async () => finish([{ id: LISTED.id, outcome: "checked" }]));
    expect(within(await column()).getByRole("status")).toHaveTextContent(
      /^Actualizado a las 11:05$/,
    );
    await update(user);
    expect(check).toHaveBeenCalledTimes(2);
  });

  it.each([
    ["offline", "Sin conexión. Actualizado a las 11:04"],
    ["failed", "No se ha podido actualizar. Actualizado a las 11:04"],
  ] as const)("says why when it is %s, until an automatic one goes well", async (how, text) => {
    const { user, clockAt, goes, interval } = start();
    await openShared(user);
    clockAt(11, 9);
    goes(how);

    await update(user);

    expect(await within(await column()).findByRole("alert")).toHaveTextContent(text);
    expect(screen.getByRole("button", { name: UPDATE })).toBeEnabled();
    await interval();
    expect(within(await column()).getByRole("alert")).toHaveTextContent(text);
    goes("checked");
    clockAt(11, 14);
    await interval();
    expect(within(await column()).queryByRole("alert")).toBeNull();
    expect(await column()).toHaveTextContent("Actualizado a las 11:14");
  });

  it("says it could not when the order itself fails", async () => {
    const check = () => Promise.reject(new Error("x"));
    const { user } = start({ overrides: { check } });
    await openShared(user);

    await update(user);

    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido actualizar.");
  });

  it("reads again the one that is not in the list, without checking the others", async () => {
    const lookAgain = vi
      .fn<RoundsBackend["lookAgain"]>()
      .mockRejectedValueOnce(offline)
      .mockResolvedValue(LUIS_LEFT);
    const { user, check, clockAt } = start({ listed: [MINUTES], overrides: { lookAgain } });
    await openShared(user);
    expect(await column()).toHaveTextContent("2 de 4 firmas");
    clockAt(11, 9);

    await update(user);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Sin conexión. Actualizado a las 11:04",
    );
    await update(user);

    await waitFor(async () => expect(await column()).toHaveTextContent("1 de 4 firmas"));
    expect(await column()).toHaveTextContent("Actualizado a las 11:09");
    expect(lookAgain).toHaveBeenCalledTimes(2);
    expect(check).not.toHaveBeenCalled();
  });

  it("goes away if the one that is not in the list is no longer shared", async () => {
    const lookAgain = () => Promise.reject({ situation: "roundLinkGone", detail: "x" });
    const { user } = start({ listed: [], overrides: { lookAgain } });
    await openShared(user);

    await update(user);

    await waitFor(async () => expect(await column()).toHaveTextContent("Ya no se comparte"));
    noUpdate();
  });

  it("reads the one in front once when there is something new, and not when there is not", async () => {
    const openAgain = vi.fn<RoundsBackend["openAgain"]>(async () => FULL);
    const { user, change } = start({ overrides: { openAgain } });
    await openShared(user);

    await update(user);
    await screen.findByRole("status");
    expect(openAgain).not.toHaveBeenCalled();
    await change([{ ...LISTED, news: true }]);

    expect(openAgain).toHaveBeenCalledOnce();
  });
});

describe("when there is something new that could not be read", () => {
  const NEWS = [{ ...LISTED, news: true }];
  const NEWER: SharedRound = {
    ...ROUND,
    signers: people({ [MARTA]: "signed", [LUIS]: "signed", [LUIS - 1]: "signed" }),
  };

  async function withUnreadNews() {
    const openAgain = vi.fn<RoundsBackend["openAgain"]>().mockRejectedValue(offline);
    const started = start({ overrides: { openAgain } });
    await openShared(started.user);
    started.clockAt(11, 9);
    await started.change(NEWS);
    await waitFor(() => expect(openAgain).toHaveBeenCalledOnce());
    return { ...started, openAgain };
  }

  it("keeps the time of what is seen, and does not insist by itself", async () => {
    const { interval, openAgain } = await withUnreadNews();

    await interval();
    await comeBack();

    expect(await column()).toHaveTextContent("Actualizado a las 11:04");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(openAgain).toHaveBeenCalledOnce();
  });

  it("reads it with «Actualizar», which finds nothing else new", async () => {
    const { user, openAgain } = await withUnreadNews();
    openAgain.mockResolvedValue(NEWER);

    await update(user);

    await waitFor(async () => expect(await column()).toHaveTextContent("3 de 4 firmas"));
    expect(within(await column()).getByRole("status")).toHaveTextContent("Actualizado a las 11:09");
    await update(user);
    await screen.findByRole("status");
    expect(openAgain).toHaveBeenCalledTimes(2);
  });

  it.each([
    ["driveUnreachable", "Sin conexión. Actualizado a las 11:04"],
    ["unexpected", "No se ha podido actualizar. Actualizado a las 11:04"],
  ])("says why «Actualizar» could not read it: %s", async (situation, text) => {
    const { user, openAgain } = await withUnreadNews();
    openAgain.mockRejectedValue({ situation, detail: "x" });

    await update(user);

    expect(await screen.findByRole("alert")).toHaveTextContent(text);
    expect(openAgain).toHaveBeenCalledTimes(2);
  });

  it("waits for the reading of what «Actualizar» has just found, without a second one", async () => {
    let finish: (round: SharedRound) => void = () => {};
    const openAgain = vi.fn(() => new Promise<SharedRound>((resolve) => (finish = resolve)));
    const { user, clockAt, willFind } = start({ overrides: { openAgain } });
    await openShared(user);
    clockAt(11, 9);
    willFind(NEWS);

    await update(user);

    expect(await screen.findByRole("status")).toHaveTextContent("Actualizando…");
    await waitFor(() => expect(openAgain).toHaveBeenCalledOnce());
    await act(async () => finish(NEWER));
    expect(within(await column()).getByRole("status")).toHaveTextContent("Actualizado a las 11:09");
    expect(await column()).toHaveTextContent("3 de 4 firmas");
    expect(openAgain).toHaveBeenCalledOnce();
  });
});

describe("the time of each document", () => {
  it("is the one of the tab in front", async () => {
    const { user, clockAt, goes, interval } = start({ listed: [LISTED, MINUTES] });
    await openShared(user);
    clockAt(11, 20);
    await user.click(screen.getByRole("button", { name: "Más formas de abrir" }));
    await user.click(screen.getByRole("menuitem", { name: /^Acta\.pdf/ }));
    await waitFor(async () => expect(await column()).toHaveTextContent("Actualizado a las 11:20"));
    goes("offline");
    await update(user);
    await screen.findByRole("alert");

    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));

    expect(await column()).toHaveTextContent("Actualizado a las 11:04");
    expect(within(await column()).queryByRole("alert")).toBeNull();
    clockAt(11, 25);
    goes("checked");
    await interval();
    expect(await column()).toHaveTextContent("Actualizado a las 11:25");
  });

  it("does not get in the way of the notice of someone signing another one", async () => {
    const { user, change } = start({ listed: [{ ...LISTED, yours: true }] });
    await openPdf(user);

    await comeBack();
    await change(
      [{ ...LISTED, yours: true, news: true }],
      [{ id: LISTED.id, documentName: "Contrato.pdf", name: "Luis Peña" }],
    );

    expect(screen.getByText("Luis Peña ha firmado Contrato.pdf")).toBeInTheDocument();
  });
});

describe("when there is nothing to update", () => {
  it.each([
    ["someone else is signing", BUSY],
    ["everyone has signed", FULL],
    ["it has expired", { ...ROUND, expired: true }],
  ])("is not offered while %s", async (_, round) => {
    const { user } = start({ round });
    await openShared(user);
    await column();

    noUpdate();
    expect(await column()).not.toHaveTextContent("Actualizado");
  });

  it("is not offered once it is no longer shared", async () => {
    const { user, change } = start();
    await openShared(user);

    await change([{ ...LISTED, status: "noLongerShared" }]);

    noUpdate();
  });

  it("is not offered while it is not known whether the signature arrived", async () => {
    const signing = aSigning();
    const { user } = start({
      listed: [],
      overrides: {
        sign: signing.sign,
        participant: async () => ({ signer: LUIS - 1, signs: true, signed: false }),
      },
    });
    await openShared(user);
    const button = await screen.findByRole("button", { name: "Firmar" });
    await waitFor(() => expect(button).toBeEnabled());
    await user.click(button);
    await waitFor(() => expect(signing.sign).toHaveBeenCalledOnce());

    await signing.finish("unknown");

    expect(await screen.findByRole("button", { name: "Comprobar" })).toBeInTheDocument();
    noUpdate();
  });

  it("is not offered while the person signs", async () => {
    const signing = aSigning();
    const { user } = start({
      listed: [],
      overrides: {
        sign: signing.sign,
        participant: async () => ({ signer: LUIS - 1, signs: true, signed: false }),
      },
    });
    await openShared(user);
    const button = await screen.findByRole("button", { name: "Firmar" });
    await waitFor(() => expect(button).toBeEnabled());

    await user.click(button);

    await waitFor(() => expect(signing.sign).toHaveBeenCalledOnce());
    noUpdate();
  });
});
