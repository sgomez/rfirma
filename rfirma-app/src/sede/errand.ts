//! El vocabulario del trámite y su puerto `SiteErrandPort`, con el doble `noErrand` y las constantes de sus relojes. Sin React.

import type { ErrorSituation } from "../errors/errorMessage";
import type { Certificate, ReaderNews } from "../signing/certificate";
import type { SigningOrder } from "../signing/flow";
import type { PreviousSignaturesReport } from "../signing/previousSignatures";
import type { PdfDocument } from "../viewer/pdf";
import type { DocumentContent, ReceivedDocument } from "./received";

/** Por qué es probable que no haya llegado la petición de la sede. */
export type ProbableCause =
  | { kind: "chromiumPermission"; promptPending: boolean }
  | { kind: "firefoxPermission" }
  | { kind: "localCaNotRecognised" };

/**
 * El trámite que abre una sede electrónica por `afirma://`, en el lado de la
 * interfaz (docs/design/ventana-de-sede.md).
 *
 * Es un **puerto** como el almacén de certificados o el origen del PDF: quien
 * habla con el canal `wss://`, con el protocolo y con el puente es el backend,
 * y esta ventana no conoce a Tauri (ADR-0017). Aquí solo vive el vocabulario
 * de lo que se enseña y el momento en el que se enseña.
 *
 * Sin React a propósito: los momentos se prueban desde aquí sin montar nada.
 */

/** Qué le pide la sede a quien está delante. */
export type SiteOperation =
  /** Firmar un documento: `sign`, `cosign`. */
  | "sign"
  /** Sólo entregar la identidad: `selectcert`. No hay firma de por medio. */
  | "selectcert";

/** El tipo de un documento según sus bytes; `unknown` se guarda como `.bin` y no se abre fuera. */
export type DocumentType =
  | "pdf"
  | "xml"
  | "invoice"
  | "png"
  | "jpeg"
  | "gif"
  | "webp"
  | "odt"
  | "ods"
  | "odp"
  | "docx"
  | "xlsx"
  | "pptx"
  | "zip"
  | "text"
  | "unknown";

/**
 * Lo que el PDF dice **de sí mismo**, que es lo único que hay para nombrarlo.
 *
 * **La petición no trae nunca el nombre del documento**: el `extraData` con el
 * nombre va en la *respuesta*, y `appname` está roto en el original. Así que no
 * hay nombre de fichero ni ruta que enseñar, y fabricar uno sería inventarlo.
 */
export interface SiteDocument {
  /** El asa con que el backend guarda los bytes: por ella se leen, se descargan y se abren. */
  handle: string;
  /** El nombre que propone la sede, o `null` si no propone ninguno. */
  name: string | null;
  /** El tipo que rFirma detecta en los bytes, nunca el que diga la sede (ADR-0050). */
  detected: DocumentType;
  /** La huella SHA-256 de los bytes, en hexadecimal. */
  sha256: string;
  /** El título de los metadatos del PDF, o `null` si no lo trae. */
  title: string | null;
  /** Cuántas páginas tiene. */
  pages: number;
  /** Cuántos bytes ocupa. */
  sizeBytes: number;
  /**
   * Qué firma pide la sede sobre las que el documento ya trae: ninguna, una
   * **cofirma**, o una **contrafirma** sobre todas o sobre las últimas. Se
   * dice antes de consentir.
   */
  round: SignatureRound;
  /** Las firmas que ya trae el documento, calculadas sobre el PDF real. */
  previousSignatures: PreviousSignaturesReport;
  /** Lo que el visor de la ampliada pinta de sus bytes. */
  content: DocumentContent;
  /** Los bytes son la huella del documento, no el documento. */
  precalculatedHash: boolean;
}

/** Lo que puede hacer la persona tras un rechazo de la sede. */
export type RefusalAction =
  | "retry"
  | "contactSite"
  | "closeOther"
  | "otherCertificate"
  | "reloadPage";

/** Cada rechazo propio de la sede, con la acción que lo cuenta. */
export const REFUSAL_ACTION_OF = {
  appendedSignaturePage: "contactSite",
  unsupportedFilter: "contactSite",
  unsupportedProtocolVersion: "contactSite",
  missingFormat: "contactSite",
  unsupportedKeyStore: "contactSite",
  errandInFlight: "closeOther",
  portsTaken: "closeOther",
  sha1: "contactSite",
  invoiceMultisignature: "contactSite",
  unsupportedCountersignature: "contactSite",
  saveCancelled: "retry",
  loadCancelled: "retry",
  cannotSaveData: "retry",
  cannotLoadData: "retry",
  batchPresignerUnreachable: "retry",
  batchPostsignerUnreachable: "retry",
  batchInvalidPresignResponse: "retry",
  batchInvalidPostsignResponse: "retry",
  batchSigningFailed: "retry",
  untrustedServerCertificate: "contactSite",
  emptyServlet: "reloadPage",
  triphaseServerUrlMissing: "contactSite",
  triphaseServerException: "retry",
  triphaseServerUnreachable: "retry",
  triphaseServerUnexpectedAnswer: "retry",
  certificateNotFound: "otherCertificate",
  folderMissing: "retry",
  unwritable: "retry",
  invalidSignature: "contactSite",
  confirmationNeeded: "contactSite",
  localBatchSign: "contactSite",
  unrecognisedType: "retry",
  siteErrandNotLive: "retry",
  pdfHasUnregisteredSignatures: "contactSite",
  secretOnTheReaderKeypad: "otherCertificate",
  userCancelled: "retry",
  promptFailed: "retry",
  unknown: "retry",
} as const satisfies Record<string, RefusalAction>;

/**
 * Por qué rFirma rechazó la petición, **clasificado** y no redactado en el
 * backend (ADR-0009): las del escritorio se cuentan con el título de su mensaje.
 */
export type RefusalSituation = SedeRefusal | NamedByTheDesk;

type SedeRefusal = keyof typeof REFUSAL_ACTION_OF;

/** Si la situación es un rechazo propio de la sede y no una del escritorio. */
export function isSedeRefusal(situation: string): situation is SedeRefusal {
  return Object.hasOwn(REFUSAL_ACTION_OF, situation);
}

/** Las situaciones del escritorio que la ventana de sede cuenta con el título de su mensaje. */
export const NAMED_BY_THE_DESK = [
  "incorrectPin",
  "pinLocked",
  "tokenAbsent",
  "expiredSession",
  "moduleNotFound",
  "pkcs12Unreadable",
  "incorrectPkcs12Password",
  "pkcs12NoPrivateKey",
  "keyKindUnsupported",
  "mechanismNotOffered",
  "notAPdf",
  "documentEncrypted",
  "documentCertified",
  "documentUnreadable",
  "boxOutOfPage",
  "pageOutOfDocument",
  "sealMismatch",
  "bridgeFailed",
  "internalFailure",
  "notAFolder",
  "folderUnreadable",
  "folderUnwritable",
  "noFreeName",
  "removalNotSupported",
  "noKeyring",
  "keyringPinMissing",
  "keyringAccessDenied",
  "keyringKeyNotDelivered",
] as const satisfies readonly ErrorSituation[];

export type NamedByTheDesk = (typeof NAMED_BY_THE_DESK)[number];

/**
 * Cómo acabó el trámite. En los tres casos **la sede ya ha recibido su
 * respuesta**: los dos canales van desacompasados a propósito, y esta
 * ventana no es el acuse sino donde vive la precisión que el código `SAF_NN` no
 * puede llevar.
 */
export type SiteOutcome =
  /**
   * Firmado y cancelado llevan el documento —el mismo que se enseñó al
   * consentir— porque es lo único que dice **qué** se acaba de firmar o dejar
   * sin firmar, y en el rechazo no hay ninguno: ocurre antes de que llegue.
   */
  | { kind: "signed"; document: SiteDocument | null }
  | { kind: "cancelled"; document: SiteDocument | null }
  /**
   * El lote entero ya está en la sede. No lleva documento porque nunca hubo
   * ninguno delante: del lote sólo se sabe cuántas firmas llevaba.
   */
  | { kind: "batchSigned"; signs: number }
  /** El fichero que pedía la sede queda escrito donde la persona eligió. */
  | { kind: "saved" }
  /** Los ficheros que la persona eligió ya se han entregado a la sede. */
  | { kind: "loaded"; fileCount: number }
  | {
      kind: "refused";
      situation: RefusalSituation;
      /** El servidor de la sede cuyo certificado TLS no se reconoce, si ese es el rechazo. */
      server?: string | null;
      /**
       * El texto crudo, sin traducir ni recortar: es lo único accionable que
       * hay en la pantalla, para llevárselo a quien mantiene la sede.
       */
      detail: string;
    };

/**
 * Qué es lo que la sede pide firmar, según el formato de su petición.
 * `null` es que el momento no lo dice: `selectcert` no firma nada y el lote
 * sólo sabe cuántas firmas lleva.
 */
export type SigningKind = "pdf" | "challenge" | "xml" | "invoice";

/**
 * Tipo de operación de firma solicitada por la sede, tal como lo emite el
 * backend: `commands::SignatureRoundView`, etiquetado por `kind` (ADR-0011).
 */
export type SignatureRound =
  | { kind: "sign" }
  | { kind: "cosign" }
  | { kind: "counter"; target: "tree" | "leafs" };

/** Un elemento del lote local, tal como lo resume el backend: con el asa de su documento y sin ruta ni contenido. */
export interface LocalBatchItem {
  /** El identificador con el que la sede nombra el elemento. */
  id: string;
  /** El asa del documento de paso del elemento, con la que se leen sus bytes y sus firmas previas. */
  document: string;
  /** El nombre del elemento, o `null` si no tiene. */
  name: string | null;
  /** El tipo que rFirma detecta en los bytes del elemento (ADR-0050). */
  detected: DocumentType;
  /** La huella SHA-256 de los bytes, en hexadecimal. */
  sha256: string;
  /** Qué es lo que se va a firmar. */
  signing: SigningKind;
  /** Si sobre el elemento se pide una firma inicial o una cofirma. */
  round: SignatureRound;
  /** Los bytes del elemento son la huella del documento, no el documento. */
  precalculatedHash: boolean;
}

/** El área de la firma visible que marca la persona, con la forma del recuadro de la firma local. */
export type MarkedArea = NonNullable<SigningOrder["placement"]>;

/** En qué momento de la secuencia está la ventana. */
export type ErrandStage =
  /**
   * El canal todavía no se ha abierto.
   */
  | { kind: "waiting" }
  /**
   * El navegador no ha conectado en el plazo previsto. El backend decide y
   * publica este momento a través del puerto.
   */
  | { kind: "unreachable"; probableCause: ProbableCause | null }
  /**
   * La página usa un cliente web anterior al mínimo. Es un aviso y no un
   * callejón: el canal ya está abierto y la operación que llegue lo sustituye.
   */
  | { kind: "oldWebClient" }
  /**
   * **El canal no se ha abierto y ya no va a abrirse**. No es el
   * umbral del reloj: aquí rFirma ya lo sabe —no le queda ni un puerto que
   * atar, o la CA local no ha entrado en ningún almacén— y por eso se enseña la
   * pantalla de reparación sin esperar los treinta segundos.
   */
  | { kind: "noChannel"; reason: NoChannelReason }
  /**
   * El corazón del trámite: una **confirmación escrita**, no el selector de
   * certificados. Aparece también con un solo certificado, salvo que
   * la persona deje elegir a la sede (ADR-0032).
   */
  | {
      kind: "consent";
      /** `null` cuando el documento no viaja, que es el caso de `selectcert`. */
      document: SiteDocument | null;
      /** Cuántas firmas lleva el lote, y `null` cuando lo que se consiente no es un lote. */
      signs: number | null;
      /** Qué se pide firmar, o `null` cuando el momento no lo dice. */
      signing: SigningKind | null;
      /** Los elementos del lote local como documentos, o `null` cuando no lo es. */
      items: readonly ReceivedDocument[] | null;
      /** Los que la sede acepta, ya filtrados por el backend. */
      certificates: readonly Certificate[];
      /**
       * Si la sede acotó la lista. Se dice **que** la acotó y nada más: nunca
       * se enumera lo que descartó ni con qué criterio.
       */
      narrowed: boolean;
      /** Si se atiende una petición con SHA-1 porque la persona lo permitió en Preferencias. */
      sha1Allowed: boolean;
      /** Si la sede pide SHA-1 y la persona no lo permite todavía: no se firma sin que lo permita. */
      sha1ToAllow: boolean;
      /** Si el servidor trifásico de la sede prepara la firma con el documento enviado. */
      throughSiteServer: boolean;
    }
  /**
   * Entre que la persona acepta y que la firma vuelve a la sede. Dos momentos,
   * y ninguno es criptográfico: las fases de la trifásica son estado interno
   * del motor y no se cuentan aquí.
   */
  | { kind: "signing"; certificate: Certificate; phase: SigningPhase }
  /**
   * La sede pide guardar un fichero y el diálogo del portal está abierto.
   *
   * Se enseña **el nombre que la sede propone y nunca una ruta** (ADR-0011),
   * y quien confirma es la persona dentro del diálogo: aquí no hay botón que
   * pulsar. `null` es que la sede no propuso ninguno. `unwritable` es que el
   * destino anterior no se dejó escribir y el diálogo vuelve a pedir otro.
   */
  | { kind: "saving"; filename: string | null; unwritable?: boolean }
  /** Lo mismo para la carga: uno o varios ficheros, según lo que pida la sede. */
  | { kind: "loading"; multiple: boolean }
  /**
   * La sede pidió comprobar las firmas que ya trae el documento y el validador
   * del original no las da por buenas sin que la persona lo confirme. Dos
   * salidas: seguir, que fija la clave y vuelve a comprobar, o cancelar.
   */
  | { kind: "confirming"; messageCode: string }
  /**
   * La sede pide la firma visible y la persona marca su área sobre el PDF antes
   * de elegir certificado. `null` es que el PDF no se ha podido abrir.
   */
  | { kind: "marking"; pdf: PdfDocument | null }
  | { kind: "outcome"; outcome: SiteOutcome }
  /**
   * No hay nada que consentir ni nada que elegir, y son **dos situaciones
   * distintas porque la salida es distinta**.
   */
  | { kind: "noCertificate"; reason: NoCertificateReason; owned: number };

/**
 * Los dos tramos de la firma, y lo que los separa es hasta dónde se puede
 * parar: mientras rFirma firma, cancelar es limpio —la sede no ha recibido
 * nada—; cuando la respuesta ya va de camino no hay nada que cancelar.
 */
export type SigningPhase = "signing" | "returning";

/**
 * Por qué no hay canal por el que hablar con la sede.
 *
 * Las dos llegan **medidas** desde el backend, y ninguna de las dos se
 * diagnostica en la ventana: la pantalla de reparación es la misma para las
 * dos, porque rFirma no puede saber si el permiso del navegador se denegó.
 */
type NoChannelReason =
  /** El canal no se ha podido abrir: sin material TLS utilizable, o sin llegar
   * a escuchar. Las dos se reparan igual; los puertos ocupados son un rechazo. */
  | "channelNotOpened"
  /** La CA local no ha entrado en ningún almacén NSS: sin ella no hay canal. */
  | "localCaMissing";

/** Por qué no hay ningún certificado con el que seguir. */
export type NoCertificateReason =
  /** No hay ninguno instalado. Tiene arreglo, y el arreglo no depende de la sede. */
  | "none"
  /** La sede los ha excluido todos. Instalar otro no arregla nada. */
  | "excluded";

/** El trámite vivo, entero. `null` es que no hay ninguno. */
export interface Errand {
  /**
   * El origen de la petición, nombrado **a secas**.
   *
   * `null` es que no hay origen válido, y entonces queda una etiqueta serena y
   * no una advertencia. **El `Origin` no se usa para rechazar el saludo**: es
   * falsificable desde cualquier programa local, así que sirve para atribuir y
   * nunca para afirmar.
   *
   * Durante la espera todavía no se sabe: llega con la petición.
   */
  origin: string | null;
  operation: SiteOperation;
  stage: ErrandStage;
  /** Presente cuando lo pide una orden de terminal (`-certgui`) y no una sede. */
  terminalOrder?: TerminalOrder;
}

/** La orden de terminal que abrió la ventana: el documento de `-i`, con su ruta completa. */
export interface TerminalOrder {
  documentPath: string;
}

/** Lo que la ventana de sede necesita del backend. */
export interface SiteErrandPort {
  /**
   * Sigue el trámite vivo. Llama a `onChange` con cada momento nuevo y
   * devuelve cómo dejar de escuchar.
   *
   * Que no llame nunca es la respuesta normal: la mayoría de los arranques de
   * rFirma no vienen de una sede.
   */
  watch(onChange: (errand: Errand | null) => void): () => void;
  /** Las noticias de los lectores de tarjetas: su estado y la lista de certificados con los filtros de la sede. */
  followReaders(onNews: (news: ReaderNews) => void): () => void;
  /** La persona consiente, con el asa del certificado que ha elegido. */
  consent(certificateId: string, useByDefault?: boolean): Promise<void>;
  /** Sigue con lo que el validador del original señaló: se vuelve a comprobar sin preguntar. */
  confirmSignatures(): Promise<void>;
  /** Cierra el diálogo del área de la firma visible con la que marcó la persona, o cancelándolo con `null`. */
  markArea(area: MarkedArea | null): Promise<void>;
  /**
   * Abandona el trámite. Libera el `idsession` y la sede recibe `CANCEL` de
   * inmediato, sin esperar a que nadie cierre nada.
   */
  cancel(): Promise<void>;
  /** Cierra la ventana. La sede ya tiene su respuesta. */
  close(): Promise<void>;
  /** Vuelve a mirar el almacén, por si se instaló uno con la ventana abierta. */
  lookAgain(): Promise<void>;
  /** Lleva a instalar un certificado, que es el arreglo de «no tienes ninguno». */
  installCertificate(): Promise<void>;
  /** Instala la CA local, sin la cual el navegador ni llega a preguntar. */
  installLocalCa(): Promise<void>;
  /** Descarta el aviso del cliente web antiguo; el trámite sigue esperando. */
  dismissWarning(): Promise<void>;
  /** Amplía la ventana del consentimiento a 1080 × 660 para ver los documentos, o la devuelve a su tamaño. */
  expandWindow(expanded: boolean): Promise<void>;
  /** Guarda tal cual el documento, donde elija la persona con el diálogo del sistema. */
  downloadDocument(handle: string): Promise<void>;
  /** Guarda un `.zip` con los documentos del consentimiento y su `SHA256SUMS`. */
  downloadAll(): Promise<void>;
  /** Abre una copia temporal del documento con la aplicación del sistema; el backend se niega si no reconoce el tipo. */
  openWith(handle: string): Promise<void>;
}

/**
 * Un trámite que no existe: la ventana no se monta.
 *
 * Es lo que se cablea mientras el canal no llegue hasta aquí, y lo que hace
 * que arrancar rFirma a mano no enseñe nunca esta ventana.
 */
export function noErrand(): SiteErrandPort {
  return {
    watch: () => () => {},
    followReaders: () => () => {},
    consent: async () => {},
    confirmSignatures: async () => {},
    markArea: async () => {},
    cancel: async () => {},
    close: async () => {},
    lookAgain: async () => {},
    installCertificate: async () => {},
    installLocalCa: async () => {},
    dismissWarning: async () => {},
    expandWindow: async () => {},
    downloadDocument: async () => {},
    downloadAll: async () => {},
    openWith: async () => {},
  };
}

/**
 * Cuánto se queda el desenlace antes de cerrarse solo (ms).
 *
 * Quince segundos y no cinco: con cinco no daba tiempo a leer, y el caso que lo
 * decide es el rechazo, donde cerrarse sola reproduciría el síntoma que el
 * aviso venía a evitar.
 */
export const OUTCOME_CLOSE_MS = 15_000;

/** Los segundos que el botón de consentir tarda en activarse cuando la persona no ha apagado la cuenta atrás. */
export const CONSENT_COUNTDOWN_SECONDS = 3;

/** La dirección que Chrome no deja abrir desde fuera: se copia, no se pulsa. */
export const CHROME_LOCAL_NETWORK_SETTINGS = "chrome://settings/content/loopbackNetwork";

/**
 * Qué palabra lleva el botón principal del consentimiento.
 *
 * `selectcert` no firma nada, así que decir «Firmar» ahí sería mentir sobre lo
 * que se está a punto de hacer.
 */
export function consentActionKey(operation: SiteOperation): "sign" | "identify" {
  return operation === "selectcert" ? "identify" : "sign";
}
