import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SigningOrder } from "./signing/flow";

const invoke = vi.hoisted(() => vi.fn());
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

const { tauriGoogleAccount, tauriRounds } = await import("./tauriRounds");

describe("the rounds ports over Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it("listens to the progress before creating the round and stops once it is created", async () => {
    const stop = vi.fn();
    const heard: unknown[] = [];
    listen.mockResolvedValue(stop);
    invoke.mockImplementation(async () => {
      listen.mock.calls[0]?.[1]({ payload: { done: 1, total: 4 } });
      return { link: "rfirma://ronda/a#b", expiresAt: 10 };
    });

    const created = await tauriRounds().create(null, ["Ana Ruiz"], true, (step) =>
      heard.push(step),
    );

    expect(listen).toHaveBeenCalledWith("round-progress", expect.any(Function));
    expect(invoke).toHaveBeenCalledExactlyOnceWith("create_round", {
      document: null,
      guests: ["Ana Ruiz"],
      organizerSigns: true,
    });
    expect(heard).toEqual([{ done: 1, total: 4 }]);
    expect(created).toEqual({ link: "rfirma://ronda/a#b", expiresAt: 10 });
    expect(stop).toHaveBeenCalledOnce();
  });

  it("stops listening when the round is not created", async () => {
    const stop = vi.fn();
    listen.mockResolvedValue(stop);
    invoke.mockRejectedValue({ situation: "driveUnreachable", detail: "timeout" });

    await expect(tauriRounds().create("doc", ["Ana Ruiz"], false, () => {})).rejects.toMatchObject({
      situation: "driveUnreachable",
    });
    expect(stop).toHaveBeenCalledOnce();
  });

  it.each([
    ["round_organizer", () => tauriRounds().organizer("doc"), { document: "doc" }],
    ["open_round", () => tauriRounds().open("mensaje"), { text: "mensaje" }],
    ["look_at_round", () => tauriRounds().lookAgain("contrato"), { id: "contrato" }],
    [
      "round_participant",
      () => tauriRounds().participant("contrato", "cert", 2),
      { id: "contrato", certificate: "cert", chosen: 2 },
    ],
    ["cancel_round_signing", () => tauriRounds().cancelSigning("contrato"), { id: "contrato" }],
    ["check_round_signature", () => tauriRounds().checkSignature("contrato"), { id: "contrato" }],
    ["list_rounds", () => tauriRounds().list(), undefined],
    ["open_remembered_round", () => tauriRounds().openAgain("acta"), { id: "acta" }],
    ["forget_round", () => tauriRounds().forget("acta"), { id: "acta" }],
    ["open_round_mail", () => tauriRounds().openMail("a", "b"), { subject: "a", message: "b" }],
  ])("asks the backend for %s", async (command, call, args) => {
    invoke.mockResolvedValue(null);
    await call();
    expect(invoke).toHaveBeenCalledExactlyOnceWith(...(args ? [command, args] : [command]));
  });

  it("tells the steps of the round being signed and not those of another", async () => {
    const stop = vi.fn();
    const heard: unknown[] = [];
    listen.mockResolvedValue(stop);
    invoke.mockImplementation(async () => {
      const emit = listen.mock.calls[0]?.[1];
      emit({ payload: { id: "otra", step: "sending" } });
      emit({ payload: { id: "contrato", step: "signing" } });
      return { outcome: "signed", round: {} };
    });
    const order = { document: "contrato" } as SigningOrder;

    const result = await tauriRounds().sign(order, 1, (step) => heard.push(step));

    expect(listen).toHaveBeenCalledWith("round-signing-progress", expect.any(Function));
    expect(invoke).toHaveBeenCalledExactlyOnceWith("sign_round", { order, chosen: 1 });
    expect(heard).toEqual(["signing"]);
    expect(result).toEqual({ outcome: "signed", round: {} });
    expect(stop).toHaveBeenCalledOnce();
  });

  it("tells the remembered rounds each time they change, until it stops listening", async () => {
    const stop = vi.fn();
    listen.mockResolvedValue(stop);
    const heard: unknown[] = [];
    const rounds = [{ id: "contrato", status: "expired" }];
    const signed = [{ id: "contrato", documentName: "Contrato.pdf", name: "Luis Peña" }];
    const completed = [{ id: "acta", documentName: "Acta.pdf" }];

    const stopListening = tauriRounds().onChanged((...told) => heard.push(told));
    expect(listen).toHaveBeenCalledWith("rounds-changed", expect.any(Function));
    const emit = () => listen.mock.calls[0]?.[1]({ payload: { rounds, signed, completed } });
    emit();
    stopListening();
    emit();

    expect(heard).toEqual([[rounds, signed, completed]]);
    await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce());
  });

  it("hears when a check starts and how each one went", async () => {
    listen.mockResolvedValue(vi.fn());
    const heard: unknown[] = [];
    const went = [{ id: "contrato", outcome: "offline" }];

    tauriRounds().onChecking(() => heard.push("empieza"));
    tauriRounds().onChecked((rounds) => heard.push(rounds));
    expect(listen.mock.calls.map(([event]) => event)).toEqual([
      "rounds-checking",
      "rounds-checked",
    ]);
    listen.mock.calls[0]?.[1]({ payload: null });
    listen.mock.calls[1]?.[1]({ payload: went });

    expect(heard).toEqual(["empieza", went]);
  });

  it("does not ask to check them until it is listening to what was subscribed before", async () => {
    const attached: Array<(stop: () => void) => void> = [];
    listen.mockImplementation(() => new Promise((resolve) => attached.push(resolve)));
    invoke.mockResolvedValue([]);
    const rounds = tauriRounds();
    rounds.onChanged(() => {});
    rounds.onChecked(() => {});

    const checking = rounds.check();
    attached[1]?.(() => {});
    await new Promise((resolve) => setTimeout(resolve));
    expect(invoke).not.toHaveBeenCalled();
    attached[0]?.(() => {});
    await checking;

    expect(invoke).toHaveBeenCalledExactlyOnceWith("check_rounds");
  });

  it("checks them even if it could not listen", async () => {
    listen.mockRejectedValue(new Error("x"));
    invoke.mockResolvedValue([]);
    const rounds = tauriRounds();
    rounds.onChanged(() => {});

    await rounds.check();

    expect(invoke).toHaveBeenCalledExactlyOnceWith("check_rounds");
  });

  it("asks the backend to check them now", async () => {
    invoke.mockResolvedValue([]);
    await tauriRounds().check();
    expect(invoke).toHaveBeenCalledExactlyOnceWith("check_rounds");
  });

  it.each([
    ["read_google_session", () => tauriGoogleAccount().read()],
    ["sign_in_to_google", () => tauriGoogleAccount().signIn()],
    ["cancel_google_sign_in", () => tauriGoogleAccount().cancelSignIn()],
    ["sign_out_of_google", () => tauriGoogleAccount().signOut()],
    ["read_google_account_email", () => tauriGoogleAccount().email()],
    ["read_own_google_client", () => tauriGoogleAccount().ownClient()],
    ["choose_own_google_client", () => tauriGoogleAccount().chooseOwnClient()],
    ["remove_own_google_client", () => tauriGoogleAccount().removeOwnClient()],
  ])("asks the backend for %s", async (command, call) => {
    invoke.mockResolvedValue("signedOut");
    await call();
    expect(invoke).toHaveBeenCalledExactlyOnceWith(command);
  });
});
