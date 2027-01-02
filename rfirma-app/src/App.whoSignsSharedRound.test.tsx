import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { RememberedRound, RoundsBackend, SharedRound } from "./rounds/round";
import { column, openShared } from "./rounds/testing/harness";
import { aRememberedRound } from "./rounds/testing/remembered";
import {
  ANA_FERRER,
  ANA_RUIZ,
  BUSY,
  FERRER_SIGNED,
  failure,
  likeTheBackend,
  MARTA,
  mine,
  names,
  noQuestion,
  other,
  people,
  ROUND,
  RUIZ_SIGNED,
  readyToSign,
  rowOf,
  sayWho,
  signButton,
  start,
  whoAreYou,
} from "./rounds/testing/signing";
import { LOOK_AGAIN_MS } from "./rounds/useRoundsInHand";
import type { Certificate } from "./signing/certificate";
import { unavailableSigningBackend } from "./signing/flow";
import { DEFAULT_VISIBLE_SIGNATURE } from "./signing/visibleSignature";

afterEach(() => {
  vi.useRealTimers();
});

describe("who the person is", () => {
  it("asks for nothing else until they choose, and then signs as them", async () => {
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user } = start({ sign, participant: likeTheBackend(() => ROUND) });
    await openShared(user);

    const who = await whoAreYou();
    expect(who).toHaveTextContent("Elige tu nombre");
    expect(screen.queryByRole("combobox", { name: "Certificado" })).not.toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Firma visible" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Página siguiente" })).toBeEnabled();
    expect(screen.queryByRole("application")).not.toBeInTheDocument();
    const summary = within(await column());
    expect(summary.queryByText("¿Quién eres?")).not.toBeInTheDocument();
    expect(summary.getAllByRole("button").map((each) => each.textContent)).toEqual(["Actualizar"]);
    await user.click(who);
    expect(names()).toEqual(["Ana Ruiz", "Ana Ferrer"]);
    await user.click(screen.getByRole("option", { name: "Ana Ferrer" }));

    expect(await whoAreYou()).toHaveTextContent("Ana Ferrer");
    expect(screen.getByRole("combobox", { name: "Certificado" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Firma visible" })).toBeInTheDocument();
    expect(await screen.findByRole("application")).toBeInTheDocument();
    expect(await rowOf("Ana Ferrer (tú)")).toBeInTheDocument();
    await user.click(await readyToSign());
    expect(sign.mock.lastCall?.[1]).toBe(ANA_FERRER);
    expect(await whoAreYou()).toBeDisabled();
  });

  it("is chosen with the keyboard, and the focus stays there", async () => {
    const { user } = start({ participant: likeTheBackend(() => ROUND) });
    await openShared(user);
    act(() => screen.getByRole("combobox", { name: "¿Quién eres?" }).focus());

    await user.keyboard("{ArrowDown}ferrer{Enter}");

    expect(await whoAreYou()).toHaveTextContent("Ana Ferrer");
    await readyToSign();
    expect(await whoAreYou()).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("combobox", { name: "Certificado" })).toHaveFocus();
  });

  it("can be corrected without losing the certificate chosen", async () => {
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user } = start({ sign, participant: likeTheBackend(() => ROUND) });
    await openShared(user);
    await sayWho(user, "Ana Ruiz");
    await user.click(screen.getByRole("combobox", { name: "Certificado" }));
    await user.click(screen.getByRole("option", { name: /FERRER GIL ANA/ }));

    await sayWho(user, "Ana Ferrer");

    expect(screen.getByRole("combobox", { name: "Certificado" })).toHaveTextContent(
      "FERRER GIL ANA",
    );
    await user.click(await readyToSign());
    const [order, signer] = sign.mock.lastCall ?? [];
    expect(order?.certificate).toBe(other.id);
    expect(signer).toBe(ANA_FERRER);
  });

  it("tells repeated names apart by their place", async () => {
    const twins = {
      ...ROUND,
      signers: ROUND.signers.map((each, position) =>
        position === ANA_FERRER ? { ...each, name: "Ana Ruiz" } : each,
      ),
    };
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user } = start({
      open: async () => twins,
      participant: likeTheBackend(() => twins),
      sign,
    });
    await openShared(user);

    await user.click(await whoAreYou());
    await user.click(screen.getAllByRole("option", { name: "Ana Ruiz" })[1] as HTMLElement);
    await user.click(await readyToSign());

    expect(sign.mock.lastCall?.[1]).toBe(ANA_FERRER);
  });

  it("can be said before choosing a certificate", async () => {
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user, participant } = start(
      { sign, participant: likeTheBackend(() => ROUND) },
      { certificates: { list: async () => [other, { ...other, id: "otro más" }] } },
    );
    await openShared(user);

    await sayWho(user, "Ana Ferrer");

    expect(await rowOf("Ana Ferrer (tú)")).toBeInTheDocument();
    await waitFor(() => expect(participant).toHaveBeenLastCalledWith("contrato", null, ANA_FERRER));
    expect(await signButton()).toBeDisabled();
    await user.click(screen.getByRole("combobox", { name: "Certificado" }));
    await user.click(screen.getAllByRole("option")[0] as HTMLElement);
    await user.click(await readyToSign());
    expect(sign.mock.lastCall?.[1]).toBe(ANA_FERRER);
  });

  it("is not asked of the only one left", async () => {
    const sign = vi.fn<RoundsBackend["sign"]>(() => new Promise(() => {}));
    const { user } = start({
      open: async () => FERRER_SIGNED,
      participant: likeTheBackend(() => FERRER_SIGNED),
      sign,
    });
    await openShared(user);

    await user.click(await readyToSign());

    expect(noQuestion()).toBe(true);
    expect(await rowOf("Ana Ruiz (tú)")).toBeInTheDocument();
    expect(sign.mock.lastCall?.[1]).toBe(ANA_RUIZ);
  });

  it("is still what they said when it cannot be looked up", async () => {
    const { user } = start({ participant: async () => Promise.reject(failure("unknown")) });
    await openShared(user);

    await sayWho(user, "Ana Ferrer");

    await readyToSign();
    expect(await rowOf("Ana Ferrer (tú)")).toBeInTheDocument();
  });

  it("stops being asked when everyone else signs meanwhile", async () => {
    let now = BUSY;
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user } = start({
      open: async () => BUSY,
      lookAgain: async () => {
        now = FERRER_SIGNED;
        return now;
      },
      participant: likeTheBackend(() => now),
    });
    await openShared(user);
    await whoAreYou();

    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS + 100));

    await readyToSign();
    expect(noQuestion()).toBe(true);
    expect(await rowOf("Ana Ruiz (tú)")).toBeInTheDocument();
  });

  it("is asked again when someone else signs in their place", async () => {
    let now = BUSY;
    const freed = {
      ...FERRER_SIGNED,
      signers: people({ [MARTA]: "signed", [ANA_FERRER]: "signed" }),
    };
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user } = start({
      open: async () => BUSY,
      lookAgain: async () => {
        now = freed;
        return now;
      },
      participant: likeTheBackend(() => now),
    });
    await openShared(user);
    await sayWho(user, "Ana Ferrer");

    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS + 100));

    await waitFor(async () => expect(await whoAreYou()).toHaveTextContent("Elige tu nombre"));
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    await user.click(await whoAreYou());
    expect(names()).toEqual(["Ana Ruiz", "Luis Peña"]);
  });

  it("keeps the name highlighted when someone comes back to the open list", async () => {
    let now: SharedRound = {
      ...ROUND,
      signers: people({ [MARTA]: "signed", [ANA_RUIZ]: "signing" }),
    };
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { user } = start({
      open: async () => now,
      lookAgain: async () => {
        now = { ...ROUND, signers: people({ [MARTA]: "signed" }) };
        return now;
      },
      participant: likeTheBackend(() => now),
    });
    await openShared(user);
    await user.click(await whoAreYou());
    expect(names()).toEqual(["Ana Ferrer", "Luis Peña"]);

    await act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS + 100));
    expect(names()).toEqual(["Ana Ruiz", "Ana Ferrer", "Luis Peña"]);
    await user.keyboard("{Enter}");

    expect(await whoAreYou()).toHaveTextContent("Ana Ferrer");
  });

  it.each([
    {
      why: "the signature fails",
      told: "El PIN no es correcto",
      signature: DEFAULT_VISIBLE_SIGNATURE,
      signer: unavailableSigningBackend(),
    },
    {
      why: "the box falls outside the page",
      told: "La firma visible se sale del documento",
      signature: { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true },
      signer: {
        ...unavailableSigningBackend(),
        padesLowerLeft: async (): Promise<[number, number]> => [10_000, 10_000],
      },
    },
  ])("leaves the failure behind when asked again after $why", async (failing) => {
    let now: SharedRound = { ...ROUND, signers: people({ [MARTA]: "signed" }) };
    let listed: RememberedRound[] = [];
    const listeners: Parameters<RoundsBackend["onChanged"]>[0][] = [];
    const { user } = start(
      {
        open: async () => now,
        openAgain: async () => now,
        list: async () => listed,
        onChanged: (listener) => {
          listeners.push(listener);
          return () => {};
        },
        participant: likeTheBackend(() => now),
        sign: async () => Promise.reject(failure("incorrectPin")),
      },
      { signer: failing.signer, initialSignature: failing.signature },
    );
    await openShared(user);
    await sayWho(user, "Ana Ferrer");
    await user.click(await readyToSign());
    expect(await screen.findByText(failing.told)).toBeInTheDocument();

    now = { ...ROUND, signers: people({ [MARTA]: "signed", [ANA_FERRER]: "signed" }) };
    listed = [{ ...aRememberedRound("Contrato.pdf", { id: "contrato" }), news: true }];
    await act(async () => {
      for (const tell of listeners) tell(listed, [], []);
    });
    await sayWho(user, "Ana Ruiz");

    await readyToSign();
    expect(screen.queryByText(failing.told)).not.toBeInTheDocument();
    expect(await whoAreYou()).toHaveTextContent("Ana Ruiz");
    expect(await whoAreYou()).toHaveFocus();
  });

  it("opens as signed with a certificate that has already signed", async () => {
    const { user } = start({
      open: async () => RUIZ_SIGNED,
      participant: async () => ({ signer: ANA_RUIZ, signs: true, signed: true }),
    });
    await openShared(user);

    expect(await screen.findByText("Firmado a las 10:32")).toBeInTheDocument();
    expect(await rowOf("Ana Ruiz (tú)")).toHaveTextContent("Firmado, 10:32");
    expect(screen.queryByRole("button", { name: "Firmar" })).not.toBeInTheDocument();
    expect(noQuestion()).toBe(true);
  });

  it("is not asked before the certificates are found, in case they have signed", async () => {
    let found: (certificates: Certificate[]) => void = () => {};
    const list = () => new Promise<Certificate[]>((resolve) => (found = resolve));
    const signed = { ...RUIZ_SIGNED, signers: people({ [ANA_RUIZ]: "signed" }) };
    const { user, participant } = start(
      {
        open: async () => signed,
        participant: async (_id, certificate) =>
          certificate === null
            ? { signer: null, signs: true, signed: false }
            : { signer: ANA_RUIZ, signs: true, signed: true },
      },
      { certificates: { list } },
    );
    await openShared(user);
    await column();
    expect(noQuestion()).toBe(true);
    expect(participant).not.toHaveBeenCalled();

    await act(async () => found([mine, other]));

    await waitFor(async () => expect(await rowOf("Ana Ruiz (tú)")).toBeInTheDocument());
    expect(noQuestion()).toBe(true);
  });
});
