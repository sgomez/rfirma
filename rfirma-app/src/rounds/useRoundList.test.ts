import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SigningOrder } from "../signing/flow";
import { inMemoryRounds, type RoundsBackend } from "./round";
import { STORY_SHARED } from "./testing/fixtures";
import { aRememberedRound } from "./testing/remembered";
import { useRoundList } from "./useRoundList";

const MINE = aRememberedRound("Contrato.pdf", { yours: true });

const clock = () => new Date();

const ORDER: SigningOrder = {
  document: MINE.id,
  certificate: "cert",
  placement: null,
} as SigningOrder;

describe("the list of joint signings", () => {
  it("includes the one just created", async () => {
    const list = vi.fn<RoundsBackend["list"]>().mockResolvedValueOnce([]).mockResolvedValue([MINE]);
    const create = async () => ({ link: "rfirma://ronda/a#b", expiresAt: 10 });
    const source = inMemoryRounds({ list, create });
    const { result } = renderHook(() => useRoundList(source, clock));
    await waitFor(() => expect(list).toHaveBeenCalledOnce());
    expect(result.current.rounds).toEqual([]);

    await act(async () => {
      await result.current.backend.create(null, ["Ana Ruiz"], true, () => {});
    });

    expect(result.current.rounds).toEqual([MINE]);
  });

  it("takes the dot off the one that is opened without waiting to read the list", async () => {
    const list = vi
      .fn<RoundsBackend["list"]>()
      .mockResolvedValueOnce([{ ...MINE, news: true }])
      .mockReturnValue(new Promise(() => {}));
    const source = inMemoryRounds({
      list,
      openAgain: async () => ({ ...STORY_SHARED, id: MINE.id }),
    });
    const { result } = renderHook(() => useRoundList(source, clock));
    await waitFor(() => expect(result.current.rounds[0]?.news).toBe(true));

    await act(async () => {
      await result.current.backend.openAgain(MINE.id);
    });

    expect(result.current.rounds).toEqual([MINE]);
  });

  it.each([
    ["signing it", (backend: RoundsBackend) => backend.sign(ORDER, 1, () => {})],
    ["checking its signature", (backend: RoundsBackend) => backend.checkSignature(MINE.id)],
  ])("no longer says that it awaits the person after %s", async (_, order) => {
    const list = vi
      .fn<RoundsBackend["list"]>()
      .mockResolvedValueOnce([{ ...MINE, status: "awaitsYou" }])
      .mockResolvedValue([MINE]);
    const signed = async () => ({ outcome: "signed" as const, round: STORY_SHARED });
    const source = inMemoryRounds({ list, sign: signed, checkSignature: signed });
    const { result } = renderHook(() => useRoundList(source, clock));
    await waitFor(() => expect(result.current.rounds[0]?.status).toBe("awaitsYou"));

    await act(async () => void (await order(result.current.backend)));

    expect(result.current.rounds).toEqual([MINE]);
  });

  it.each([
    ["signing it", (backend: RoundsBackend) => backend.sign(ORDER, 1, () => {})],
    ["checking its signature", (backend: RoundsBackend) => backend.checkSignature(MINE.id)],
  ])(
    "has attended after %s the notices from before, not the ones from meanwhile",
    async (_, order) => {
      let tell: Parameters<RoundsBackend["onChanged"]>[0] = () => {};
      const notice = () => tell([{ ...MINE, news: true }], [], []);
      let meanwhile = () => {};
      const signed = async () => {
        await Promise.resolve();
        meanwhile();
        return { outcome: "signed" as const, round: { ...STORY_SHARED, id: MINE.id } };
      };
      const onChanged: RoundsBackend["onChanged"] = (listener) => {
        tell = listener;
        return () => {};
      };
      const source = inMemoryRounds({ sign: signed, checkSignature: signed, onChanged });
      const { result } = renderHook(() => useRoundList(source, clock));
      await act(async () => notice());
      expect(result.current.unattended).toHaveProperty([MINE.id]);

      await act(async () => void (await order(result.current.backend)));
      expect(result.current.unattended).toEqual({});

      meanwhile = notice;
      await act(async () => void (await order(result.current.backend)));
      expect(result.current.unattended).toHaveProperty([MINE.id]);
    },
  );

  it("no longer says that it awaits the person once their certificate is recognized", async () => {
    const list = vi
      .fn<RoundsBackend["list"]>()
      .mockResolvedValueOnce([{ ...MINE, status: "awaitsYou", yours: false }])
      .mockResolvedValue([MINE]);
    const source = inMemoryRounds({
      list,
      participant: async () => ({ signer: 0, signs: true, signed: true }),
    });
    const { result } = renderHook(() => useRoundList(source, clock));
    await waitFor(() => expect(result.current.rounds[0]?.status).toBe("awaitsYou"));

    await act(async () => void (await result.current.backend.participant(MINE.id, "cert", null)));

    expect(result.current.rounds).toEqual([MINE]);
  });

  it("stays as it was when it cannot be read", async () => {
    const list = vi
      .fn<RoundsBackend["list"]>()
      .mockResolvedValueOnce([MINE])
      .mockRejectedValue({ situation: "unknown", detail: "x" });
    const source = inMemoryRounds({ list });
    const { result } = renderHook(() => useRoundList(source, clock));
    await waitFor(() => expect(result.current.rounds).toEqual([MINE]));

    await act(async () => result.current.backend.forget("otra"));

    expect(list).toHaveBeenCalledTimes(2);
    expect(result.current.rounds).toEqual([MINE]);
  });
});
