//! Los puertos de Tauri de la firma: certificados, las tres etapas, la rúbrica, la última firma visible, el sello, el destino, la apertura del firmado y la Firma en lote.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { classify } from "./errors/classify";
import type {
  Certificate,
  CertificateStore,
  ReaderNews,
  ReaderStatus,
  SiteDefault,
} from "./signing/certificate";
import type {
  Destination,
  DestinationSource,
  SignedDocumentOpener,
  SingleDestination,
} from "./signing/destination";
import type { SignedDocument, SigningBackend } from "./signing/flow";
import type {
  MassSigningBackend,
  MassSigningList,
  MassSigningProgress,
  MassSigningReport,
} from "./signing/massSigning";
import type { PreviousSignaturesReport } from "./signing/previousSignatures";
import type { Rubric, RubricPicker, RubricSituation } from "./signing/rubric";
import type { StoreSecret } from "./signing/secret";
import type { StampComposer } from "./signing/stampPreview";
import type {
  RememberedVisibleSignature,
  VisibleSignatureMemory,
} from "./signing/visibleSignature";
import { stage } from "./tauriStage";
import { pdfjsLoader } from "./viewer/pdfjsLoader";

const CARD_READERS = "card-readers";

/**
 * Los certificados de los tokens conectados, los dos gestos de Preferencias
 * sobre los `.p12` instalados y las noticias de los lectores. Listar no pide el PIN.
 */
export function tauriCertificateStore(): CertificateStore {
  return {
    list: () => invoke<readonly Certificate[]>("list_certificates"),
    listOtherThanCards: () => invoke<readonly Certificate[]>("list_certificates_other_than_cards"),
    install: () => invoke<boolean>("install_certificate"),
    remove: (id) => invoke<void>("remove_certificate", { id }),
    emptyStore: () => invoke<void>("empty_installed_store"),
    readSiteDefault: () => invoke<SiteDefault>("read_site_default_certificate"),
    chooseSiteDefault: (id) => invoke<void>("choose_site_default_certificate", { id }),
    forgetSiteDefault: () => invoke<void>("forget_site_default_certificate"),
    followReaders: (onNews) => {
      let listening = true;
      let heard = false;
      const stopping = listen<ReaderNews>(CARD_READERS, (event) => {
        heard = true;
        if (listening) onNews(event.payload);
      });
      // El backend no guarda los eventos: lo anunciado antes de escuchar se lee.
      void stopping
        .then(() => invoke<ReaderStatus>("read_card_readers"))
        .then((reader) => {
          if (listening && !heard) onNews({ reader, certificates: null });
        });
      return () => {
        listening = false;
        void stopping.then((stop) => stop());
      };
    },
  };
}

/**
 * Las tres etapas, cada una en su orden.
 *
 * El ciclo a medias **no vive aquí**: entre la prefirma y la postfirma lo
 * guarda el backend, que es quien tiene el sello de sesión. Este objeto no
 * tiene estado, y eso es lo que impide que la ventana pueda alterar el sello
 * que la postfirma exige idéntico (ADR-0016).
 */
export function tauriSigningBackend(): SigningBackend {
  return {
    presign: (order) => stage(() => invoke<StoreSecret>("begin_signing", { order })),
    sign: (pin) => stage(() => invoke<void>("sign_with_pin", { pin })),
    postsign: (singleDestinationId = null) =>
      stage(() => invoke<SignedDocument>("finish_signing", { destination: singleDestinationId })),
    padesLowerLeft: (placement) => invoke<[number, number]>("pades_lower_left", { placement }),
    previousSignatures: (document) =>
      invoke<PreviousSignaturesReport>("previous_signatures", { document }),
    signedDocumentSignatures: () => invoke<PreviousSignaturesReport>("signed_document_signatures"),
    discard: cancelSigning,
  };
}

/**
 * Olvida el ciclo a medias cuando se cancela en el diálogo del PIN.
 *
 * Quien la llama es `useSigning.cancel`, a través del puerto: por eso está
 * enchufada como `discard` arriba y no exportada suelta para que alguien se
 * acuerde de invocarla.
 */
function cancelSigning(): Promise<void> {
  return invoke<void>("cancel_signing");
}

/**
 * La rúbrica ya normalizada, tal como la devuelve `choose_rubric`. Es
 * `commands::RubricView` de Rust, campo a campo: el JPEG en Base64, sin el
 * prefijo `data:` —lo antepone aquí, que es quien sabe que es para un
 * `<img>`— y sus dimensiones.
 */
interface RubricViewPayload {
  base64: string;
  width: number;
  height: number;
}

/**
 * Lo que devuelve elegir una rúbrica, tal cual lo emite Rust. Es
 * `commands::RubricChoiceView`, campo a campo: la imagen adoptada o por qué
 * no se ha podido, nunca las dos.
 */
interface RubricChoiceViewPayload {
  rubric: RubricViewPayload | null;
  failure: { situation: string; detail: string } | null;
}

/**
 * El selector de la rúbrica, por la orden que abre el diálogo del portal
 * desde Rust y adopta lo elegido en `RubricStore`.
 *
 * Cancelar el diálogo devuelve `null`, y **no es un fallo**: es lo que deja
 * la rúbrica ya elegida como estaba. Una imagen que no vale tampoco revienta
 * la promesa —viaja como `{ failure }`, con el panel de firma todavía
 * abierto (ADR-0010)—, así que `choose` no necesita `try`/`catch`: las seis
 * situaciones de `RubricSituation` llegan ya clasificadas en la propia
 * respuesta.
 */
function rubricOf(payload: RubricViewPayload): Rubric {
  const { base64, width, height } = payload;
  return { dataUrl: `data:image/jpeg;base64,${base64}`, width, height };
}

export function tauriRubricPicker(): RubricPicker {
  return {
    choose: async () => {
      const outcome = await invoke<RubricChoiceViewPayload | null>("choose_rubric");
      if (outcome === null) return null;
      if (outcome.rubric !== null) return { rubric: rubricOf(outcome.rubric) };
      const failure = outcome.failure;
      if (failure === null) return null;
      return {
        failure: {
          situation: failure.situation as RubricSituation,
          detail: failure.detail,
        },
      };
    },
    stored: async () => {
      const found = await invoke<RubricViewPayload | null>("read_rubric");
      return found === null ? null : rubricOf(found);
    },
  };
}

/** Modelo, frase y «Con rúbrica» de la última firma visible configurada: `remembered_visible_signature`. */
export function tauriVisibleSignatureMemory(): VisibleSignatureMemory {
  return {
    read: () => invoke<RememberedVisibleSignature>("remembered_visible_signature"),
  };
}

/**
 * El sello de verdad, antes de firmar: `preview_signature`.
 *
 * Debajo hay un **ciclo trifásico en seco** con un `PK1` inventado, que
 * devuelve un PDF cuyos bytes visibles están medidos idénticos a los del
 * firmado de verdad. No pide PIN —el certificado elegido es público y se lee
 * sin él— y lo que devuelve **se tira**: firmar de verdad vuelve a prefirmar
 * desde cero.
 *
 * Los bytes viajan como bytes, igual que en `read_document`, y se abren con el
 * mismo `pdf.js` que pinta el original: por eso la vista previa no es una
 * imitación de nada, es el mismo compositor y el mismo lector.
 */
export function tauriStampComposer(): StampComposer {
  return stampComposerOver("preview_signature");
}

/** El sello sobre el documento de una firma conjunta abierta, que no está en el disco. */
export function tauriRoundStampComposer(): StampComposer {
  return stampComposerOver("preview_round_signature");
}

function stampComposerOver(command: string): StampComposer {
  const loader = pdfjsLoader();
  return {
    compose: async (order) => {
      try {
        const bytes = await invoke<ArrayBuffer>(command, { order });
        return { ok: true, pdf: await loader.load(new Uint8Array(bytes)) };
      } catch (thrown) {
        // La vista previa **no es una puerta**: el fallo se cuenta y
        // se sigue pudiendo firmar, así que aquí no se relanza nada.
        const named = classify(thrown);
        return {
          ok: false,
          failure: {
            situation: named.situation === "unknown" ? "documentUnreadable" : named.situation,
            detail: named.detail,
          },
        };
      }
    },
  };
}

/**
 * Dónde caerá el documento que hay delante: `preview_destination`, y
 * `choose_single_destination` para fijarlo solo para esta firma.
 *
 * Lo compone el backend con la misma carpeta comprobada y el mismo
 * `landing_for` con los que va a escribir después, así que el pie enseña lo que
 * va a ocurrir y no una promesa parecida.
 */
export function tauriDestinations(): DestinationSource {
  return {
    previewFor: (documentId, singleDestinationId = null) =>
      invoke<Destination>("preview_destination", {
        id: documentId,
        destination: singleDestinationId,
      }),
    chooseSingle: (documentId) =>
      invoke<SingleDestination | null>("choose_single_destination", { id: documentId }),
  };
}

/**
 * Abrir el PDF firmado y su carpeta: `open_signed_document` y
 * `open_signed_folder`.
 *
 * **No se les manda ninguna ruta**, porque la ventana no tiene ninguna
 * (ADR-0011): lo que abren es el fichero que dejó la última postfirma, que es
 * justo el que el resumen tiene delante. El complemento `opener` se llama desde
 * Rust por lo mismo que el del diálogo, y debajo es el portal
 * `OpenURI`.
 */
export function tauriSignedDocumentOpener(): SignedDocumentOpener {
  return {
    openDocument: (documentId) =>
      documentId === undefined
        ? invoke<void>("open_signed_document")
        : invoke<void>("open_opened_document", { document: documentId }),
    openFolder: (documentId) =>
      documentId === undefined
        ? invoke<void>("open_signed_folder")
        : invoke<void>("open_opened_folder", { document: documentId }),
  };
}

const MASS_SIGNING_DROPPED = "mass-signing-dropped";
const MASS_SIGNING_PROGRESS = "mass-signing-progress";

/** La lista de la Firma en lote en el backend, y el evento con que lo soltado es para ella. */
export function tauriMassSigning(): MassSigningBackend {
  return {
    chooseFiles: () => invoke<MassSigningList | null>("choose_mass_signing_files"),
    chooseFolder: () => invoke<MassSigningList | null>("choose_mass_signing_folder"),
    addDropped: () => invoke<MassSigningList>("add_dropped_to_mass_signing"),
    review: (pages) => invoke<MassSigningList>("review_mass_signing", { pages }),
    mark: (ids, included, pages) =>
      invoke<MassSigningList>("mark_mass_signing", { ids, included, pages }),
    retry: (pages) => invoke<MassSigningList>("retry_mass_signing", { pages }),
    chooseDestination: (pages) =>
      invoke<MassSigningList | null>("choose_mass_signing_destination", { pages }),
    restart: () => invoke<MassSigningList>("restart_mass_signing"),
    sign: (order) => invoke<MassSigningReport>("sign_mass_signing", { order }),
    stop: () => invoke<void>("stop_mass_signing"),
    openDestination: () => invoke<void>("open_mass_signing_destination"),
    onProgress: (listener) => {
      let listening = true;
      const stopping = listen<MassSigningProgress>(MASS_SIGNING_PROGRESS, (event) => {
        if (listening) listener(event.payload);
      });
      return () => {
        listening = false;
        void stopping.then((stop) => stop());
      };
    },
    onDropped: (listener) => {
      let listening = true;
      const stopping = listen(MASS_SIGNING_DROPPED, () => {
        if (listening) listener();
      });
      return () => {
        listening = false;
        void stopping.then((stop) => stop());
      };
    },
  };
}
