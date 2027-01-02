import { act, screen, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RoundsBackend, SharedRound } from "./rounds/round";
import {
  CONTRACT,
  center,
  luisSigns,
  MINUTES,
  SIGNED,
  sharedOf,
  startListing as start,
  tab,
} from "./rounds/testing/listing";
import { LOOK_AGAIN_MS } from "./rounds/useRoundsInHand";

const DONE = "Ya han firmado todos Contrato.pdf. Guarda tu copia.";
const COMPLETED = { id: CONTRACT.id, documentName: CONTRACT.documentName };
const COMPLETE = { ...CONTRACT, status: "signedByAll", missing: 0, news: true } as const;
const LUIS_SIGNING = sharedOf(CONTRACT, { luis: "signing" });
const LUIS_SIGNED = sharedOf(CONTRACT, { luis: "signed" });

describe("what the first check finds", () => {
  it.each([
    ["who has signed", { ...CONTRACT, news: true }, [luisSigns], [], SIGNED],
    ["that everyone has signed", COMPLETE, [], [COMPLETED], DONE],
  ])("is told on opening the window: %s", async (_, found, signed, completed, text) => {
    const listeners = new Set<Parameters<RoundsBackend["onChanged"]>[0]>();
    start([found], {
      onChanged: (listener) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
      check: async () => {
        for (const listener of listeners) listener([found], signed, completed);
        return [];
      },
    });

    expect(await screen.findByText(text)).toBeInTheDocument();
  });
});

describe("waiting for someone else to finish signing", () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

  async function whileLuisSigns() {
    const lookAgain = vi.fn<RoundsBackend["lookAgain"]>(async () => LUIS_SIGNING);
    const started = start([CONTRACT, MINUTES], { lookAgain });
    started.openAgain.mockResolvedValueOnce(LUIS_SIGNING);
    await started.user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");
    return { ...started, lookAgain };
  }

  async function openMenu(user: UserEvent) {
    await user.click(screen.getByRole("button", { name: "Más formas de abrir" }));
    return within(screen.getByRole("menu"));
  }

  async function goToMinutes(user: UserEvent) {
    await user.click((await openMenu(user)).getByRole("menuitem", { name: /^Acta/ }));
    await tab("Acta.pdf");
  }

  async function goToPreferences(user: UserEvent) {
    await user.click(screen.getByRole("button", { name: "Menú" }));
    await user.click(screen.getByRole("menuitem", { name: "Preferencias…" }));
    await screen.findByRole("region", { name: "Preferencias" });
  }

  it.each([
    ["in another tab", goToMinutes],
    ["under Preferences", goToPreferences],
  ])("does not read the one %s, and the check tells that it is complete", async (_, leave) => {
    const { user, change, lookAgain } = await whileLuisSigns();
    await leave(user);

    await pass(2 * LOOK_AGAIN_MS);
    expect(lookAgain).not.toHaveBeenCalled();
    await change([COMPLETE, MINUTES], [], [COMPLETED]);

    expect(await screen.findByText(DONE)).toBeInTheDocument();
  });

  it("leaves the dot of what is new after dismissing the notice, until it is opened", async () => {
    const { user, change, openAgain, remember } = await whileLuisSigns();
    await goToMinutes(user);
    await change([COMPLETE, MINUTES], [], [COMPLETED]);
    await pass(2 * LOOK_AGAIN_MS);
    await user.click(await screen.findByRole("button", { name: "Descartar" }));
    const contract = async () =>
      (await openMenu(user)).getByRole("menuitem", { name: /^Contrato/ });
    const withNews = await contract();
    expect(within(withNews).getByRole("img", { name: "Hay novedades" })).toBeInTheDocument();
    openAgain.mockImplementation(async () => {
      remember([{ ...COMPLETE, news: false }, MINUTES]);
      return LUIS_SIGNED;
    });

    await user.click(withNews);

    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
    expect(within(await contract()).queryByRole("img", { name: "Hay novedades" })).toBeNull();
  });

  it("reads the one in front, and tells nothing", async () => {
    const { lookAgain } = await whileLuisSigns();
    lookAgain.mockResolvedValue(LUIS_SIGNED);

    await pass(LOOK_AGAIN_MS);

    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
    expect(lookAgain).toHaveBeenCalledExactlyOnceWith(CONTRACT.id);
    expect(screen.queryByText(SIGNED)).not.toBeInTheDocument();
  });

  it("goes on when its tab is back in front", async () => {
    const { user, lookAgain } = await whileLuisSigns();
    await goToMinutes(user);
    await pass(2 * LOOK_AGAIN_MS);
    expect(lookAgain).not.toHaveBeenCalled();
    lookAgain.mockResolvedValue(LUIS_SIGNED);

    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));
    await pass(LOOK_AGAIN_MS);

    expect(await screen.findByText("2 de 3 firmas")).toBeInTheDocument();
  });

  it("keeps what a reading found if its tab was left halfway", async () => {
    const { user, lookAgain } = await whileLuisSigns();
    let finish: (round: SharedRound) => void = () => {};
    lookAgain.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
    await pass(LOOK_AGAIN_MS);
    await goToMinutes(user);
    await act(async () => finish(LUIS_SIGNED));

    await user.click(screen.getByRole("tab", { name: "Contrato.pdf" }));
    await tab("Contrato.pdf");

    expect(screen.getByText("2 de 3 firmas")).toBeInTheDocument();
    expect(lookAgain).toHaveBeenCalledOnce();
  });
});
