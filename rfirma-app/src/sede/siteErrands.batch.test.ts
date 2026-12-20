import { describe, expect, it, vi } from "vitest";
import type { SiteErrandView } from "./siteErrands";
import { certificate, DOCUMENT_SHA256, watched } from "./testing/fixtures/siteErrands";

/** Grada A: el lote, remoto y local, contra las órdenes dobladas (TD-78). */

describe("el lote remoto", () => {
  const ASKING_TO_SIGN_THE_BATCH: SiteErrandView = {
    origin: "sede.ejemplo.gob.es",
    stage: {
      kind: "askingToSignTheBatch",
      signs: 3,
      certificates: [certificate()],
      narrowed: false,
      notAccepted: 0,
      alreadyChosen: null,
      withoutAsking: false,
      sha1Allowed: false,
      sha1ToAllow: false,
    },
  };

  it("consents alone with the only candidate when the backend says so", async () => {
    const { push, calls, last } = watched();
    push({
      origin: "sede.ejemplo.gob.es",
      stage: {
        kind: "askingToSignTheBatch",
        signs: 3,
        certificates: [certificate()],
        narrowed: false,
        notAccepted: 0,
        alreadyChosen: "handle-1",
        withoutAsking: true,
        sha1Allowed: false,
        sha1ToAllow: false,
      },
    });

    await vi.waitFor(() =>
      expect(last()?.stage).toMatchObject({ outcome: { kind: "batchSigned" } }),
    );
    expect(calls.beginSigning).toHaveBeenCalledWith("handle-1");
  });

  it("closes the batch with the secret alone, without a postsign of its own", async () => {
    const { push, port, seen, calls, last } = watched();
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(calls.signWithPin).toHaveBeenCalledWith("");
    expect(calls.finishSigning).not.toHaveBeenCalled();
    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: { kind: "batchSigned", signs: 3 },
    });
    expect(seen.map((errand) => errand?.stage.kind)).toEqual(["consent", "signing", "outcome"]);
  });

  it("allows SHA-1 just this once before beginning to sign a batch that asks for it", async () => {
    const order: string[] = [];
    const { push, port, last } = watched({
      allowSha1Once: async () => {
        order.push("allowSha1Once");
      },
      beginSigning: async () => {
        order.push("beginSigning");
        return { ok: true, value: { kind: "typedOnScreen" } };
      },
    });
    push({
      origin: "sede.ejemplo.gob.es",
      stage: {
        kind: "askingToSignTheBatch",
        signs: 3,
        certificates: [certificate()],
        narrowed: false,
        notAccepted: 0,
        alreadyChosen: null,
        withoutAsking: false,
        sha1Allowed: false,
        sha1ToAllow: true,
      },
    });
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(order).toEqual(["allowSha1Once", "beginSigning"]);
  });

  it("does not allow SHA-1 for a batch that does not ask for it", async () => {
    const { push, port, calls, last } = watched();
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(calls.allowSha1Once).not.toHaveBeenCalled();
  });

  it("names the batch's own refusals as the refusal table knows them", async () => {
    const { push, port, last } = watched({
      signWithPin: async () => ({
        ok: false,
        failure: {
          situation: "presignerUnreachable",
          detail: "no se ha podido contactar con el presigner",
          attemptsLeft: null,
        },
      }),
    });
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: {
        kind: "refused",
        situation: "batchPresignerUnreachable",
        detail: "no se ha podido contactar con el presigner",
      },
    });
  });

  it("keeps the refusal the backend showed while the batch was failing", async () => {
    const shown: SiteErrandView = {
      origin: "sede.ejemplo.gob.es",
      stage: {
        kind: "outcome",
        outcome: {
          kind: "refused",
          situation: "untrustedServerCertificate",
          detail: "SAF_26: certificado no reconocido",
          server: "lote.ejemplo.gob.es",
        },
      },
    };
    const { push, port, last } = watched({
      signWithPin: async () => {
        push(shown);
        await vi.waitFor(() => expect(last()?.stage.kind).toBe("outcome"));
        return {
          ok: false,
          failure: {
            situation: "presignerUnreachable",
            detail: "certificado no reconocido",
            attemptsLeft: null,
          },
        };
      },
    });
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(last()?.stage).toMatchObject({
      outcome: { server: "lote.ejemplo.gob.es", detail: "SAF_26: certificado no reconocido" },
    });
  });

  it("ends the errand on a wrong pin instead of asking for it again", async () => {
    const { push, port, last } = watched({
      signWithPin: async () => ({
        ok: false,
        failure: { situation: "incorrectPin", detail: "el PIN no es correcto", attemptsLeft: 2 },
      }),
    });
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: {
        kind: "refused",
        situation: "incorrectPin",
        detail: "el PIN no es correcto",
      },
    });
  });

  it("tells the token situation when the secret cannot even be asked for in a batch", async () => {
    const { push, port, last } = watched({
      beginSigning: async () => ({
        ok: false,
        failure: { situation: "tokenAbsent", detail: "no hay token", attemptsLeft: null },
      }),
    });
    push(ASKING_TO_SIGN_THE_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: { kind: "refused", situation: "tokenAbsent", detail: "no hay token" },
    });
  });
});

const LOCAL_ITEM = {
  id: "001",
  document: "handle-001",
  name: null,
  detected: "pdf",
  sha256: DOCUMENT_SHA256,
  signing: "pdf",
  round: { kind: "sign" },
  precalculatedHash: false,
} as const;

describe("el lote local", () => {
  const ASKING_TO_SIGN_THE_LOCAL_BATCH: SiteErrandView = {
    origin: "sede.ejemplo.gob.es",
    stage: {
      kind: "askingToSignTheLocalBatch",
      items: [
        { ...LOCAL_ITEM, id: "001", document: "handle-001", detected: "pdf" },
        {
          ...LOCAL_ITEM,
          id: "002",
          document: "handle-002",
          signing: "challenge",
          detected: "unknown",
        },
        { ...LOCAL_ITEM, id: "003", document: "handle-003", signing: "xml", detected: "xml" },
      ],
      certificates: [certificate()],
      narrowed: false,
      notAccepted: 0,
      alreadyChosen: null,
      withoutAsking: false,
      sha1Allowed: false,
      sha1ToAllow: false,
    },
  };

  it("reads the previous signatures and the content of every element by its handle", async () => {
    const read: [string, string][] = [];
    const { push, calls, last } = watched({
      readContent: async (id, detected) => {
        read.push([id, detected]);
        return { kind: "text", text: `leído como ${detected}` };
      },
    });

    push(ASKING_TO_SIGN_THE_LOCAL_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    expect(calls.previousSignatures.mock.calls.map(([id]) => id)).toEqual([
      "handle-001",
      "handle-002",
      "handle-003",
    ]);
    expect(read).toEqual([
      ["handle-001", "pdf"],
      ["handle-002", "unknown"],
      ["handle-003", "xml"],
    ]);
    const stage = last()?.stage;
    if (stage?.kind !== "consent") throw new Error("no es un consentimiento");
    expect(stage.items?.map((item) => [item.id, item.content])).toEqual([
      ["001", { kind: "text", text: "leído como pdf" }],
      ["002", { kind: "text", text: "leído como unknown" }],
      ["003", { kind: "text", text: "leído como xml" }],
    ]);
  });

  it("marks the elements that carry a hash and reads neither their content nor their signatures", async () => {
    const read: string[] = [];
    const { push, calls, last } = watched({
      readContent: async (id) => {
        read.push(id);
        return { kind: "text", text: "contenido" };
      },
    });
    push({
      origin: "sede.ejemplo.gob.es",
      stage: {
        kind: "askingToSignTheLocalBatch",
        items: [
          { ...LOCAL_ITEM, id: "001", document: "handle-001" },
          { ...LOCAL_ITEM, id: "002", document: "handle-002", precalculatedHash: true },
        ],
        certificates: [certificate()],
        narrowed: false,
        notAccepted: 0,
        alreadyChosen: null,
        withoutAsking: false,
        sha1Allowed: false,
        sha1ToAllow: false,
      },
    });
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    const stage = last()?.stage;
    if (stage?.kind !== "consent") throw new Error("no es un consentimiento");
    expect(stage.items?.map((item) => [item.id, item.precalculatedHash === true])).toEqual([
      ["001", false],
      ["002", true],
    ]);
    expect(stage.items?.[1]?.content).toEqual({ kind: "none" });
    expect(read).toEqual(["handle-001"]);
    expect(calls.previousSignatures.mock.calls.map(([id]) => id)).toEqual(["handle-001"]);
  });

  it("closes the local batch with the secret alone, without a postsign of its own", async () => {
    const { push, port, calls, last } = watched();
    push(ASKING_TO_SIGN_THE_LOCAL_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(calls.signWithPin).toHaveBeenCalledWith("");
    expect(calls.finishSigning).not.toHaveBeenCalled();
    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: { kind: "batchSigned", signs: 3 },
    });
  });

  it("allows SHA-1 just this once before beginning to sign a local batch that asks for it", async () => {
    const order: string[] = [];
    const { push, port, last } = watched({
      allowSha1Once: async () => {
        order.push("allowSha1Once");
      },
      beginSigning: async () => {
        order.push("beginSigning");
        return { ok: true, value: { kind: "typedOnScreen" } };
      },
    });
    push({
      ...ASKING_TO_SIGN_THE_LOCAL_BATCH,
      stage: {
        ...ASKING_TO_SIGN_THE_LOCAL_BATCH.stage,
        sha1ToAllow: true,
      } as SiteErrandView["stage"],
    });
    await vi.waitFor(() =>
      expect(last()?.stage).toMatchObject({ kind: "consent", sha1ToAllow: true }),
    );

    await port.consent("handle-1");

    expect(order).toEqual(["allowSha1Once", "beginSigning"]);
  });

  it("does not allow SHA-1 for a local batch that does not ask for it", async () => {
    const { push, port, calls, last } = watched();
    push(ASKING_TO_SIGN_THE_LOCAL_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(calls.allowSha1Once).not.toHaveBeenCalled();
  });

  it("names the local batch's own refusals as the refusal table knows them", async () => {
    const { push, port, last } = watched({
      signWithPin: async () => ({
        ok: false,
        failure: { situation: "signingFailed", detail: "fallo al firmar", attemptsLeft: null },
      }),
    });
    push(ASKING_TO_SIGN_THE_LOCAL_BATCH);
    await vi.waitFor(() => expect(last()?.stage.kind).toBe("consent"));

    await port.consent("handle-1");

    expect(last()?.stage).toEqual({
      kind: "outcome",
      outcome: {
        kind: "refused",
        situation: "batchSigningFailed",
        detail: "fallo al firmar",
      },
    });
  });
});
