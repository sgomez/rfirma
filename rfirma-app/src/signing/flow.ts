//! Las tres etapas de la firma trifásica en el lado de la interfaz: la orden de firma, el puerto `SigningBackend` y su doble `unavailableSigningBackend` (ADR-0001).
/**
 * La clave privada **nunca** sale de la tarjeta: Java prepara (prefirma) y
 * ensambla (postfirma), y la única etapa que toca la clave es la de en medio,
 * que corre en Rust contra el módulo PKCS#11. La interfaz no firma nada; solo
 * pide cada etapa por su turno y enseña en cuál va.
 */

import type { PageSet } from "../placement/pageSets";
import type { PreviousSignaturesReport } from "./previousSignatures";
import type { StoreSecret } from "./secret";
import type { TokenFailure } from "./token";
import type { VisibleContent } from "./visibleSignature";

/** Las tres etapas, en el orden en que ocurren. */
export type SigningStage = "presign" | "sign" | "postsign";

/** El orden es dato, no adorno: el diálogo de progreso lo recorre. */
export const SIGNING_STAGES: readonly SigningStage[] = ["presign", "sign", "postsign"];

/** El documento ya firmado, tal como lo deja el destino (ADR-0011). */
export interface SignedDocument {
  /** El nombre del fichero resultante. La ruta no se enseña nunca. */
  name: string;
  /** El nombre de la carpeta donde quedó, no su ruta. */
  folder: string;
  /**
   * Cuántos bytes ocupa el fichero que ha quedado.
   *
   * Lo cuenta la postfirma al escribirlo y **no se recalcula** abriéndolo otra
   * vez: la ventana ni siquiera conoce su ruta para poder hacerlo.
   */
  sizeBytes: number;
}

/**
 * La orden de firma: todo lo que distingue esta firma de otra.
 *
 * Va entera en la etapa 1 y **no se guarda en la ventana** a medias: entre la
 * prefirma y la postfirma el ciclo vive en el backend, que es quien tiene el
 * sello de sesión. Lo que la ventana no tiene no lo puede alterar (ADR-0016).
 */
export interface SigningOrder {
  /** El identificador que acuñó el backend al abrir el documento. */
  document: string;
  /**
   * El **asa** del certificado elegido, la que acuñó el backend al listar.
   *
   * No es la etiqueta: las etiquetas se repiten, y por etiqueta se firmaba
   * siempre con el primero de los dos. La referencia entera no puede cruzar
   * —lleva la ruta del módulo y el `configdir` del perfil (ADR-0011)—, así que
   * lo que viaja es el asa y el backend reencuentra el resto.
   */
  certificate: string;
  /**
   * Dónde cae el recuadro, en **espacio de usuario PDF**, con la
   * `MediaBox` y la `/Rotate` de la página; `null` si la firma no es visible.
   *
   * No en puntos PAdES: la inversa de la rotación que iText aplica al cerrar el
   * documento la hace `signing::placement` en el backend, y con ella viene la
   * guardia. Una tabla por rotación en TypeScript sería una copia de
   * ese módulo, y divergiría en la primera esquina.
   */
  placement: {
    /**
     * La página cuya `MediaBox` y `/Rotate` acompañan al recuadro, **1-based**
     * como la numera `pdf.js`. Es la primera del conjunto: el widget se replica
     * idéntico en todas, así que cualquiera daría la misma conversión.
     */
    page: number;
    /** En qué páginas se estampa el recuadro. */
    pages: PageSet;
    /** Cuántas páginas tiene el documento, para validar el destino. */
    pageCount: number;
    /** `[x0, y0, x1, y1]` de la `MediaBox`. */
    mediaBox: readonly [number, number, number, number];
    /** La `/Rotate` en grados. */
    rotation: number;
    /** `[x0, y0, x1, y1]` del recuadro en espacio de usuario. */
    rect: readonly [number, number, number, number];
  } | null;
  /** El modelo elegido. */
  content: VisibleContent;
  /** Si la firma visible lleva la rúbrica. Común a los tres modelos. */
  withRubric: boolean;
  /** La fecha y hora ya formateadas, **las mismas** de la vista previa. */
  signedAt: string;
  /** La rúbrica ya normalizada, en Base64; `null` si no la hay. */
  rubric: string | null;
  /** El idioma de las etiquetas del recuadro. */
  language: string;
  /**
   * Que la persona ya ha dicho que sí a cofirmar un PDF con **firmas que
   * rFirma no sabe leer**.
   *
   * Sin ese permiso el backend no le manda al puente
   * `allowCosigningUnregisteredSignatures`, y el puente aborta la cofirma:
   * eso es lo correcto mientras nadie haya contestado a la pregunta.
   */
  allowUnregisteredSignatures: boolean;
}

/** La sección de firmar: si corre, cómo se firma y cómo se vuelve del fallo. */
export interface SigningSection {
  /** Mientras la firma corre, el botón no acepta un segundo empujón. */
  running: boolean;
  /** El texto del botón de firmar, si no es el de siempre. */
  label?: string;
  /** Si el botón no deja firmar aunque todo lo demás esté listo. */
  disabled?: boolean;
  sign: () => void | Promise<void>;
  /** Cierra el error y vuelve al panel, con el ciclo a medias olvidado en el backend. */
  back: () => void;
}

/** Lo que devuelve una etapa: salió, o falló con una situación clasificada. */
export type StageResult<T> = { ok: true; value: T } | { ok: false; failure: TokenFailure };

/**
 * Quien firma de verdad. Puerto por lo mismo que los demás: el recorrido vive
 * en la ventana y las tres etapas viven en el backend.
 *
 * Las tres son métodos distintos y no una sola llamada **a propósito**: entre
 * la prefirma y la firma se pide el PIN, y el diálogo de progreso enseña en qué
 * etapa va. Una única `sign()` que hiciera las tres dejaría a la interfaz sin
 * nada que contar durante los segundos que tarda la postfirma.
 */
export interface SigningBackend {
  /**
   * Etapa 1: prepara lo que hay que firmar. No toca la clave privada.
   *
   * Devuelve **cómo hay que pedirle el secreto al almacén**:
   * la ventana la lee para decidir entre abrir el diálogo del secreto y firmar
   * directo.
   */
  presign(order: SigningOrder): Promise<StageResult<StoreSecret>>;
  /**
   * Etapa 2: firma el hash en la tarjeta, con el secreto que ya se tiene: el
   * PIN que el usuario tecleó, o la cadena vacía cuando `presign` devolvió
   * `notNeeded` y nadie ha tecleado nada.
   */
  sign(pin: string): Promise<StageResult<void>>;
  /**
   * Etapa 3: ensambla el PDF firmado y lo deja en el destino.
   *
   * Con `singleDestinationId` cae en el destino elegido para esta firma
   * (ADR-0011); `null` o nada, en la preferencia de carpeta de siempre.
   */
  postsign(singleDestinationId?: string | null): Promise<StageResult<SignedDocument>>;
  /**
   * La esquina inferior izquierda de `placement.rect`, convertida a puntos
   * PAdES.
   *
   * No es una etapa de la firma trifásica —no toca el ciclo ni la clave—: es
   * geometría pura, la misma `T⁻¹` de `signing::placement` que arma la orden
   * de verdad. Vive en este puerto y no en uno aparte porque quien la calcula
   * es el mismo backend, y duplicar el puerto para una sola llamada sería más
   * ruido que el que ahorra.
   */
  padesLowerLeft(
    placement: NonNullable<SigningOrder["placement"]>,
  ): Promise<readonly [number, number]>;
  /**
   * Las firmas que ya trae el documento, con quién firmó y cuándo.
   *
   * Se pide al abrir o cargar el documento, no al firmar: es el informe con
   * el que se monta el aviso de firmas previas del panel.
   */
  previousSignatures(document: string): Promise<PreviousSignaturesReport>;
  /** Las firmas del documento que se acaba de firmar, la propia incluida. */
  signedDocumentSignatures(): Promise<PreviousSignaturesReport>;
  /**
   * Olvida el ciclo a medias: la cuarta operación **no es una etapa**, es la
   * salida.
   *
   * Está en el puerto y no suelta en `tauri.ts` porque el ciclo a medias lo
   * guarda el backend, y quien lo abre es quien tiene que poder cerrarlo. Sin
   * esto, cancelar en el diálogo del PIN devolvía la ventana al panel y dejaba
   * vivos —hasta cerrar la aplicación— el PDF en Base64, los atributos CAdES a
   * firmar, el sello de sesión y, si ya se había tecleado, el PKCS#1 de la
   * tarjeta.
   *
   * Es idempotente: cancelar sin ciclo abierto no es un fallo.
   */
  discard(): Promise<void>;
}

/**
 * Un firmante que **no firma**, y lo dice.
 *
 * Quien firma de verdad es `tauriSigningBackend`, así que esto ya
 * no es el relleno de `main.tsx` sino un doble: sirve para montar la ventana en
 * una prueba sin backend, y para cualquier composición que no deba llegar a
 * firmar. Falla diciendo la verdad en vez de fingir una firma, que es lo único
 * que no puede hacer un doble en una aplicación de firma.
 */
export function unavailableSigningBackend(): SigningBackend {
  const missing = <T>(): Promise<StageResult<T>> =>
    Promise.resolve({
      ok: false,
      failure: {
        situation: "unknown",
        detail: "no hay orden de firma expuesta todavia",
        attemptsLeft: null,
      },
    });
  return {
    presign: missing,
    sign: missing,
    postsign: missing,
    padesLowerLeft: () => Promise.reject(new Error("no hay orden de firma expuesta todavia")),
    previousSignatures: async () => ({
      signatures: [],
      warningCount: 0,
      tone: "information",
      changedAfterLastSignature: false,
      findings: [],
    }),
    signedDocumentSignatures: async () => ({
      signatures: [],
      warningCount: 0,
      tone: "information",
      changedAfterLastSignature: false,
      findings: [],
    }),
    discard: async () => {},
  };
}
