import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/event", () => ({ listen }));

const {
  tauriCertificateStore,
  tauriDestinations,
  tauriMassSigning,
  tauriRubricPicker,
  tauriSigningBackend,
  tauriRoundStampComposer,
  tauriStampComposer,
  tauriVisibleSignatureMemory,
} = await import("./tauriSigning");

const anOrder = {
  document: "/run/user/1000/doc/1e8b83b9/contrato.pdf",
  certificate: "Firma",
  placement: {
    page: 3,
    pages: { only: [3] },
    pageCount: 10,
    mediaBox: [0, 0, 595, 842] as const,
    rotation: 0,
    rect: [72, 500, 272, 600] as const,
  },
  content: { model: "complete" as const },
  withRubric: false,
  signedAt: "31/08/26, 12:00:00",
  rubric: null,
  language: "es",
  allowUnregisteredSignatures: false,
};

/**
 * **Grada A**: `invoke` es un doble, así que lo que se prueba es la costura —qué
 * orden se llama, con qué, y cómo vuelve un fallo—, no el backend.
 */
describe("los puertos de firma sobre Tauri", () => {
  // Con cuerpo de bloque, y no `() => invoke.mockReset()`: esa forma devuelve
  // el propio doble, y vitest llama a lo que devuelve un hook como su función
  // de limpieza. El doble se invocaría otra vez al terminar la prueba —fuera
  // de todo `try`— y una implementación que lanza pondría en rojo una prueba
  // que ya había pasado.
  beforeEach(() => {
    invoke.mockReset();
  });

  it("asks each stage by its own command, and in the order the ADR fixes", async () => {
    invoke.mockResolvedValue(undefined);
    const backend = tauriSigningBackend();

    await backend.presign(anOrder);
    await backend.sign("1234");
    await backend.postsign();

    expect(invoke.mock.calls.map(([command]) => command)).toEqual([
      "begin_signing",
      "sign_with_pin",
      "finish_signing",
    ]);
  });

  /**
   * La cuarta operación del puerto: la salida. La orden existía y estaba
   * registrada en `lib.rs` sin que nadie la llamara, que es exactamente el
   * agujero que deja el ciclo a medias vivo en memoria.
   */
  it("wires the discard of the half-open cycle to cancel_signing", async () => {
    invoke.mockResolvedValue(undefined);

    await tauriSigningBackend().discard();

    expect(invoke).toHaveBeenCalledWith("cancel_signing");
  });

  it("sends the order whole to the presignature and nothing else after it", () => {
    invoke.mockResolvedValue(undefined);

    void tauriSigningBackend().presign(anOrder);

    expect(invoke).toHaveBeenCalledWith("begin_signing", { order: anOrder });
  });

  it("lands the postsignature on the preference's folder without a single destination", async () => {
    invoke.mockResolvedValue(undefined);

    await tauriSigningBackend().postsign();

    expect(invoke).toHaveBeenCalledWith("finish_signing", { destination: null });
  });

  it("lands the postsignature on the single destination chosen for this signature", async () => {
    invoke.mockResolvedValue(undefined);

    await tauriSigningBackend().postsign("single-42");

    expect(invoke).toHaveBeenCalledWith("finish_signing", { destination: "single-42" });
  });

  /**
   * ID-190: la ventana decide entre abrir el diálogo del secreto y firmar
   * directo con lo que devuelve la prefirma, así que ese valor tiene que
   * cruzar tal cual y no perderse en `void`.
   */
  it("passes the store's secret shape from the presignature through, unchanged", async () => {
    invoke.mockResolvedValue({ kind: "notNeeded" });

    const outcome = await tauriSigningBackend().presign(anOrder);

    expect(outcome).toEqual({ ok: true, value: { kind: "notNeeded" } });
  });

  /**
   * ID-105: la conversión a puntos PAdES no tiene copia en TypeScript, así
   * que el diálogo de páginas sin sello la pide por esta orden, en vez de
   * recalcularla.
   */
  it("asks the backend for the PAdES corner instead of computing it", async () => {
    invoke.mockResolvedValue([50, 145]);

    const lowerLeft = await tauriSigningBackend().padesLowerLeft(anOrder.placement);

    expect(invoke).toHaveBeenCalledWith("pades_lower_left", { placement: anOrder.placement });
    expect(lowerLeft).toEqual([50, 145]);
  });

  it("never sends the PIN with anything else", async () => {
    // El PIN va solo, en su propia orden y después de la prefirma: mandarlo
    // junto al documento sería pedir el secreto que desbloquea la clave antes
    // de saber si el documento se puede firmar.
    invoke.mockResolvedValue(undefined);

    await tauriSigningBackend().sign("1234");

    expect(invoke).toHaveBeenCalledWith("sign_with_pin", { pin: "1234" });
  });

  it("keeps the situation and the raw detail that the backend classified", async () => {
    invoke.mockImplementation(() =>
      Promise.reject({
        situation: "incorrectPin",
        detail: "CKR_PIN_INCORRECT (C_Login)",
        attemptsLeft: 2,
      }),
    );

    const outcome = await tauriSigningBackend().sign("0000");

    expect(outcome).toEqual({
      ok: false,
      failure: {
        situation: "incorrectPin",
        detail: "CKR_PIN_INCORRECT (C_Login)",
        attemptsLeft: 2,
      },
    });
  });

  it("falls back to unknown without losing the text of what it could not classify", async () => {
    // Lo que no venga clasificado —una excepción del propio puente de Tauri,
    // una orden que no existe— cae en `unknown` **con su texto**. Perderlo
    // sería quedarse sin lo único que sirve para diagnosticarlo (ADR-0009).
    invoke.mockImplementation(() => Promise.reject(new Error("command begin_signing not found")));

    const outcome = await tauriSigningBackend().presign(anOrder);

    expect(outcome).toEqual({
      ok: false,
      failure: {
        situation: "unknown",
        detail: "command begin_signing not found",
        attemptsLeft: null,
      },
    });
  });

  it("asks the token for its certificates without a PIN in sight", async () => {
    invoke.mockResolvedValue([]);

    await tauriCertificateStore().list();

    expect(invoke).toHaveBeenCalledWith("list_certificates");
  });

  it("lists the stores that are not cards with its own command", async () => {
    invoke.mockResolvedValue([]);

    await tauriCertificateStore().listOtherThanCards();

    expect(invoke).toHaveBeenCalledWith("list_certificates_other_than_cards");
  });

  it("reads, sets and removes the default certificate for sites with their own commands", async () => {
    invoke.mockResolvedValue({ kind: "unset" });

    await tauriCertificateStore().readSiteDefault();
    await tauriCertificateStore().chooseSiteDefault("2a02");
    await tauriCertificateStore().forgetSiteDefault();

    expect(invoke).toHaveBeenCalledWith("read_site_default_certificate");
    expect(invoke).toHaveBeenCalledWith("choose_site_default_certificate", { id: "2a02" });
    expect(invoke).toHaveBeenCalledWith("forget_site_default_certificate");
  });

  it("empties the rFirma store with its own command", async () => {
    invoke.mockResolvedValue(undefined);

    await tauriCertificateStore().emptyStore();

    expect(invoke).toHaveBeenCalledWith("empty_installed_store");
  });
});

/**
 * **Grada A**: las noticias de los lectores contra un `listen` falso. El nombre
 * del evento es el de `CARD_READERS` en el backend.
 */
describe("las noticias de los lectores sobre Tauri", () => {
  beforeEach(() => {
    listen.mockReset();
    invoke.mockReset();
    invoke.mockResolvedValue({ kind: "noReader" });
  });

  async function settled() {
    for (let turn = 0; turn < 5; turn++) await Promise.resolve();
  }

  function listening() {
    let handler: (event: { payload: unknown }) => void = () => {};
    const stop = vi.fn();
    listen.mockImplementation((_name: string, onEvent: typeof handler) => {
      handler = onEvent;
      return Promise.resolve(stop);
    });
    return { emit: (payload: unknown) => handler({ payload }), stop };
  }

  it("hands on what the backend says about the readers, by the event's name", () => {
    const window = listening();
    const heard: unknown[] = [];

    tauriCertificateStore().followReaders((news) => heard.push(news));
    window.emit({ reader: { kind: "reading" }, certificates: null });

    expect(listen.mock.calls[0]?.[0]).toBe("card-readers");
    expect(heard).toEqual([{ reader: { kind: "reading" }, certificates: null }]);
  });

  it("stops listening, even before listening is ready, and hears nothing after", async () => {
    const window = listening();
    const heard: unknown[] = [];

    tauriCertificateStore().followReaders((news) => heard.push(news))();
    window.emit({ reader: { kind: "noCard" }, certificates: null });
    await Promise.resolve();

    expect(heard).toEqual([]);
    expect(window.stop).toHaveBeenCalled();
  });

  it("reads, once listening, the status announced before the window mounted", async () => {
    listening();
    invoke.mockResolvedValue({ kind: "noCard" });
    const heard: unknown[] = [];

    tauriCertificateStore().followReaders((news) => heard.push(news));
    await settled();

    expect(invoke).toHaveBeenCalledWith("read_card_readers");
    expect(heard).toEqual([{ reader: { kind: "noCard" }, certificates: null }]);
  });

  it("keeps the news heard while the read was on its way, which is newer", async () => {
    const window = listening();
    let answer: (status: unknown) => void = () => {};
    invoke.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const heard: unknown[] = [];

    tauriCertificateStore().followReaders((news) => heard.push(news));
    await settled();
    window.emit({ reader: { kind: "reading" }, certificates: null });
    answer({ kind: "noCard" });
    await settled();

    expect(heard).toEqual([{ reader: { kind: "reading" }, certificates: null }]);
  });
});

/**
 * **Grada A**: el ciclo en seco que compone el sello, contra el mismo `invoke`
 * falso. Lo que se prueba es la costura —qué orden se llama y cómo vuelve un
 * fallo—, no el puente: los bytes de verdad los mide el sondeo del #115.
 */
describe("el puerto del sello sobre Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("asks for the dry run with the very order that would be signed", async () => {
    invoke.mockResolvedValue(new Uint8Array([0x25, 0x50, 0x44, 0x46]).buffer);

    await tauriStampComposer().compose(anOrder);

    expect(invoke).toHaveBeenCalledWith("preview_signature", { order: anOrder });
  });

  it("asks for the one of a shared document to who has it open", async () => {
    invoke.mockResolvedValue(new Uint8Array([0x25, 0x50, 0x44, 0x46]).buffer);

    await tauriRoundStampComposer().compose(anOrder);

    expect(invoke).toHaveBeenCalledWith("preview_round_signature", { order: anOrder });
  });

  /**
   * ID-111: la vista previa **no es una puerta**. El puerto no relanza nada, así
   * que quien lo llama no tiene un `catch` que decida si se puede firmar.
   */
  it("names the failure instead of rejecting, so signing stays possible", async () => {
    invoke.mockImplementation(() =>
      Promise.reject({
        situation: "documentUnreadable",
        detail: "el documento tiene contraseña",
        attemptsLeft: null,
      }),
    );

    const composed = await tauriStampComposer().compose(anOrder);

    expect(composed).toEqual({
      ok: false,
      failure: {
        situation: "documentUnreadable",
        detail: "el documento tiene contraseña",
      },
    });
  });
});

/**
 * **Grada A**: el puerto de la rúbrica contra el mismo `invoke` falso.
 *
 * Ni el caso bueno ni el rechazado revientan la promesa: las seis
 * situaciones de `RubricSituation` llegan clasificadas dentro de la propia
 * respuesta, así que `choose` nunca rechaza por una imagen que no vale.
 */
describe("el puerto de la rúbrica sobre Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("asks the backend to open the dialog, and nothing else", async () => {
    invoke.mockResolvedValue(null);

    await tauriRubricPicker().choose();

    expect(invoke.mock.calls.map(([command]) => command)).toEqual(["choose_rubric"]);
  });

  it("reads a cancelled dialog as no rubric, and not as a failure", async () => {
    invoke.mockResolvedValue(null);

    await expect(tauriRubricPicker().choose()).resolves.toBeNull();
  });

  it("turns the adopted image into a rubric with a data url and its size", async () => {
    invoke.mockResolvedValue({
      rubric: { base64: "/9j/", width: 200, height: 80 },
      failure: null,
    });

    const choice = await tauriRubricPicker().choose();

    expect(choice).toEqual({
      rubric: { dataUrl: "data:image/jpeg;base64,/9j/", width: 200, height: 80 },
    });
  });

  it("keeps the situation and the raw detail of an image that was refused", async () => {
    invoke.mockResolvedValue({
      rubric: null,
      failure: { situation: "notAnAcceptedImage", detail: "no es PNG ni JPEG" },
    });

    const choice = await tauriRubricPicker().choose();

    expect(choice).toEqual({
      failure: { situation: "notAnAcceptedImage", detail: "no es PNG ni JPEG" },
    });
  });

  it("asks the backend for what a previous session adopted, and nothing else", async () => {
    invoke.mockResolvedValue(null);

    await tauriRubricPicker().stored();

    expect(invoke.mock.calls.map(([command]) => command)).toEqual(["read_rubric"]);
  });

  it("reads no stored rubric as null", async () => {
    invoke.mockResolvedValue(null);

    await expect(tauriRubricPicker().stored()).resolves.toBeNull();
  });

  it("turns the stored image into the same rubric shape as choosing one", async () => {
    invoke.mockResolvedValue({ base64: "/9j/", width: 200, height: 80 });

    const found = await tauriRubricPicker().stored();

    expect(found).toEqual({ dataUrl: "data:image/jpeg;base64,/9j/", width: 200, height: 80 });
  });

  it("asks the backend for the visible signature a previous session configured", async () => {
    invoke.mockResolvedValue({ content: null, withRubric: false });

    await tauriVisibleSignatureMemory().read();

    expect(invoke.mock.calls.map(([command]) => command)).toEqual(["remembered_visible_signature"]);
  });

  it("returns what the backend remembers, unchanged", async () => {
    const remembered = { content: { model: "rubricOnly" as const }, withRubric: true };
    invoke.mockResolvedValue(remembered);

    await expect(tauriVisibleSignatureMemory().read()).resolves.toEqual(remembered);
  });
});

/**
 * **Grada A**: el destino sobre Tauri. Quien lo compone —la carpeta comprobada
 * y el nombre con su homónimo resuelto— es `app::documents::where_it_lands`, y
 * está probado allí; aquí solo se comprueba la costura.
 */
describe("el puerto del destino sobre Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("asks where the open document will land, by its identifier and never by a path", async () => {
    invoke.mockResolvedValue({
      folder: "Documentos",
      name: "contrato-firmado.pdf",
      writable: true,
    });

    const destination = await tauriDestinations().previewFor("1e8b83b9");

    expect(invoke).toHaveBeenCalledWith("preview_destination", {
      id: "1e8b83b9",
      destination: null,
    });
    expect(destination).toEqual({
      folder: "Documentos",
      name: "contrato-firmado.pdf",
      writable: true,
    });
  });

  it("asks with the single destination's id when this signature has one", async () => {
    invoke.mockResolvedValue({
      folder: "Escritorio",
      name: "contrato-firmado.pdf",
      writable: true,
    });

    await tauriDestinations().previewFor("1e8b83b9", "single-42");

    expect(invoke).toHaveBeenCalledWith("preview_destination", {
      id: "1e8b83b9",
      destination: "single-42",
    });
  });

  it("opens the save dialog for a single signature, by the document's identifier", async () => {
    invoke.mockResolvedValue({
      id: "single-42",
      folder: "Escritorio",
      name: "contrato-firmado.pdf",
      writable: true,
    });

    const chosen = await tauriDestinations().chooseSingle("1e8b83b9");

    expect(invoke).toHaveBeenCalledWith("choose_single_destination", { id: "1e8b83b9" });
    expect(chosen).toEqual({
      id: "single-42",
      folder: "Escritorio",
      name: "contrato-firmado.pdf",
      writable: true,
    });
  });

  it("reads a cancelled save dialog as no choice", async () => {
    invoke.mockResolvedValue(null);

    await expect(tauriDestinations().chooseSingle("1e8b83b9")).resolves.toBeNull();
  });
});

describe("la Firma en lote sobre Tauri", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it("signs with the order and stops and opens the destination by their own commands", async () => {
    invoke.mockResolvedValue(undefined);
    const massSigning = tauriMassSigning();

    await massSigning.sign(anOrder);
    await massSigning.stop();
    await massSigning.openDestination();

    expect(invoke.mock.calls).toEqual([
      ["sign_mass_signing", { order: anOrder }],
      ["stop_mass_signing"],
      ["open_mass_signing_destination"],
    ]);
  });

  it("hands each document that comes out of the batch to the listener, until it stops listening", async () => {
    const stop = vi.fn();
    let deliver: (event: { payload: unknown }) => void = () => {};
    listen.mockImplementation(async (_name, handler) => {
      deliver = handler;
      return stop;
    });
    const heard = vi.fn();

    const unlisten = tauriMassSigning().onProgress(heard);
    deliver({ payload: { position: 1, total: 2 } });
    unlisten();
    deliver({ payload: { position: 2, total: 2 } });

    expect(listen).toHaveBeenCalledWith("mass-signing-progress", expect.any(Function));
    expect(heard).toHaveBeenCalledExactlyOnceWith({ position: 1, total: 2 });
  });
});
