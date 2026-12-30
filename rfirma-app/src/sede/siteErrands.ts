//! El adaptador de `SiteErrandPort` sobre las órdenes del backend (`SiteCommands`): la suscripción y el recorrido de marcar, confirmar, consentir, firmar, guardar, cargar y cancelar. Sin React y sin Tauri.

import type { Certificate, ReaderNews } from "../signing/certificate";
import type { StageResult } from "../signing/flow";
import {
  NO_PREVIOUS_SIGNATURES,
  type PreviousSignaturesReport,
} from "../signing/previousSignatures";
import type { StoreSecret } from "../signing/secret";
import type { PdfDocument } from "../viewer/pdf";
import type {
  DocumentType,
  Errand,
  ErrandStage,
  LocalBatchItem,
  MarkedArea,
  SiteDocument,
  SiteErrandPort,
  SiteOutcome,
} from "./errand";
import {
  batchDocumentOf,
  documentInPlay,
  documentOf,
  errandOf,
  refusedBy,
  refusedByTheBatch,
} from "./errandConversion";
import type { DocumentContent } from "./received";
import type {
  DescribedDocument,
  PortalResult,
  SecretResult,
  SiteErrandView,
  SiteStageView,
} from "./siteErrandView";

export type { DescribedDocument, SiteErrandView } from "./siteErrandView";

/** La firma que la persona dejó sin la contraseña del PDF: la sede ya ha recibido `CANCEL`. */
const DECLINED = "userCancelled";

/** El destino elegido no se dejó escribir: el guardado sigue pendiente y se vuelve a pedir otro. */
function isUnwritableDestination(done: PortalResult<boolean>): boolean {
  return !done.ok && done.failure.situation === "saveDestinationUnwritable";
}

/**
 * **El `SiteErrandPort` de verdad**, el que sustituye a `noErrand()`.
 *
 * No conoce a Tauri, y por eso está aquí y no en `tauri.ts`: recibe las órdenes
 * del backend ya envueltas en [`SiteCommands`] —una función por orden— y lo que
 * pone de su parte es la única cosa que hay que pensar, que es **la conversión
 * de lo que llega a lo que la ventana espera**, delegada en
 * `errandConversion.ts`. El fichero que sabe que debajo hay Tauri sigue siendo
 * uno solo, y allí cada método es una línea.
 *
 * # Los momentos no vienen todos del backend
 *
 * El backend empuja sus momentos por el evento (`SiteStageView`) y la ventana
 * conoce alguno más (`ErrandStage`). Los que faltan —los dos tramos de la
 * firma— **son de este adaptador**, porque nacen y mueren dentro de una llamada
 * suya: `site_begin_signing` arranca la firma, `sign_with_pin` ejecuta la
 * firma y `site_finish_signing` entrega. El
 * backend no tiene nada que publicar entremedias, y sondearle por ello sería
 * inventar un ir y venir que no existe.
 */

/**
 * **Las órdenes del trámite, una función por orden.**
 *
 * Es la costura que hace probable a este adaptador sin Tauri: las
 * pruebas enchufan dobles y comprueban la conversión y la suscripción, que es
 * lo único que aquí se decide.
 */
export interface SiteCommands {
  /**
   * Se suscribe al evento del trámite y devuelve cómo dejar de escuchar. Que no llegue nunca es la
   * respuesta normal.
   */
  watch(onView: (view: SiteErrandView) => void): () => void;
  /** Las noticias de los lectores de tarjetas, hasta que se llame a lo que devuelve. */
  followReaders(onNews: (news: ReaderNews) => void): () => void;
  /**
   * `read_site_errand`: en qué momento está el trámite **ahora**, para la
   * ventana que acaba de montarse.
   *
   * El evento sólo lo oye quien ya estaba escuchando, y el primer momento se
   * publica antes de que el frontal exista. Por eso ese se **pide**, igual que
   * la invocación con documento pide la suya, y los siguientes se escuchan.
   * `null` es la respuesta de una ventana que no es de sede.
   */
  readErrand(): Promise<SiteErrandView | null>;
  /** `site_identify`: la persona se identifica ante la sede. */
  identify(certificate: string, useByDefault?: boolean): Promise<StageResult<void>>;
  /** `site_confirm_signatures`: fija la clave confirmada y vuelve a validar. */
  confirmSignatures(): Promise<StageResult<void>>;
  /** `site_mark_area`: `true` si el trámite sigue al consentimiento, `false` si la sede ya tiene su respuesta. */
  markArea(area: MarkedArea | null): Promise<StageResult<boolean>>;
  /** `site_decline`: la sede recibe `CANCEL` en el acto. */
  decline(): Promise<void>;
  /** `site_begin_signing`: prefirma, y dice cómo pedir el secreto. */
  beginSigning(certificate: string, useByDefault?: boolean): Promise<StageResult<StoreSecret>>;
  /** `sign_with_pin`: la misma orden que el recorrido local (ADR-0001). */
  signWithPin(secret: string): Promise<SecretResult<void>>;
  /** `site_finish_signing`: postfirma, y la sede recibe la firma. */
  finishSigning(): Promise<StageResult<void>>;
  /**
   * `site_save_file`: abre el diálogo del portal y escribe donde la persona eligió. `true` si
   * hay que enseñar el desenlace de guardado; `false` si era el cierre de un `signandsave` que
   * ya se enseñó como firmado.
   */
  saveFile(): Promise<PortalResult<boolean>>;
  /**
   * `site_load_files`: abre el selector del portal y sigue con lo que la persona eligió.
   * Cuántos ficheros se han entregado a la sede, o `null` si el trámite sigue con un paso más
   * (`signandsave` con el documento ya elegido).
   */
  loadFiles(): Promise<PortalResult<number | null>>;
  /** `site_install_certificate`. `false` es que se cerró el diálogo sin elegir. */
  installCertificate(): Promise<boolean>;
  /** `site_look_again`: continúa el trámite, no lo reinicia. */
  lookAgain(): Promise<void>;
  /** `site_allow_sha1_once`: permite SHA-1 solo en esta operación, sin tocar Preferencias. */
  allowSha1Once(): Promise<void>;
  /** `install_local_ca`: sin ella el navegador ni llega a preguntar. */
  installLocalCa(): Promise<void>;
  /** `close_site_window`. */
  closeWindow(): Promise<void>;
  /** `site_dismiss_the_warning`: al descartarlo se abre el canal que retenía. */
  dismissWarning(): Promise<void>;
  /** Lo que el PDF dice de sí mismo, o `null` si no se ha podido leer. */
  describeDocument(id: string): Promise<DescribedDocument | null>;
  /** El PDF abierto para marcar sobre él el área de la firma visible, o `null` si no se ha podido abrir. */
  openDocument(id: string): Promise<PdfDocument | null>;
  /** Las firmas que ya trae el documento, igual que pide `journey/usePreviousSignatures.ts` en escritorio. */
  previousSignatures(id: string): Promise<PreviousSignaturesReport>;
  /** Lo que el visor de la ampliada pinta del documento, leído por su asa según el tipo detectado. */
  readContent(id: string, detected: DocumentType): Promise<DocumentContent>;
  /** `site_expand_window`: amplía la ventana del consentimiento o la devuelve a su tamaño. */
  expandWindow(expanded: boolean): Promise<void>;
  /** `site_download_document`: guarda el documento tal cual donde elija la persona. */
  downloadDocument(handle: string): Promise<void>;
  /** `site_download_all`: guarda un `.zip` con los documentos y su `SHA256SUMS`. */
  downloadAll(): Promise<void>;
  /** `site_open_with`: abre una copia del documento con la aplicación del sistema. */
  openWith(handle: string): Promise<void>;
}

/**
 * El puerto de verdad, contra las órdenes del backend.
 *
 * Se construye **una sola vez**, fuera del árbol de React: `SedeWindow` se
 * resuscribe cuando el puerto cambia de identidad, y uno nuevo en cada pintada
 * lo haría en bucle.
 */
export function siteErrands(commands: SiteCommands): SiteErrandPort {
  let listener: ((errand: Errand | null) => void) | null = null;
  let errand: Errand | null = null;
  /** Con qué certificado y sobre qué se está firmando: un documento o un lote. */
  let signing: {
    certificate: Certificate;
    document: SiteDocument | null;
    signs: number | null;
  } | null = null;
  /**
   * Cuántos momentos han llegado. Leer el documento es asíncrono, así que uno
   * que llegue mientras se lee tiene que ganar: sin este contador, una lectura
   * lenta repintaría un consentimiento ya caducado.
   */
  let arrivals = 0;

  const publish = (next: Errand | null) => {
    errand = next;
    listener?.(next);
  };

  /** Cambia de momento sin tocar el origen ni la operación del trámite vivo. */
  const move = (stage: ErrandStage) => {
    if (errand !== null) publish({ ...errand, stage });
  };

  const finish = (outcome: SiteOutcome) => {
    signing = null;
    move({ kind: "outcome", outcome });
  };

  /**
   * El diálogo del portal, que es quien pregunta en los momentos de guardar y
   * de cargar.
   *
   * Sale **solo**, en cuanto el momento llega: la ventana no tiene ahí ningún
   * botón porque quien confirma es la persona dentro del diálogo, y la ruta
   * que elija no vuelve nunca hasta aquí (ADR-0011). Lo que sigue lo publica el
   * backend, salvo que la orden falle: eso es un desenlace.
   */
  const openPortal = async (stage: SiteStageView, arrival: number) => {
    if (stage.kind !== "saving" && stage.kind !== "loading") return;
    if (stage.kind === "saving") {
      let done = await commands.saveFile();
      while (isUnwritableDestination(done) && arrival === arrivals) {
        move({ kind: "saving", filename: stage.filename, unwritable: true });
        done = await commands.saveFile();
      }
      if (arrival !== arrivals) return;
      if (!done.ok) {
        finish(refusedBy(done.failure));
        return;
      }
      // `false` es el cierre de un `signandsave`, ya enseñado como firmado:
      // aquí no hay nada más que enseñar.
      if (done.value) finish({ kind: "saved" });
      return;
    }
    const done = await commands.loadFiles();
    if (arrival !== arrivals) return;
    if (!done.ok) {
      finish(refusedBy(done.failure));
      return;
    }
    // `null` es que el trámite sigue: `signandsave` continúa con el
    // documento ya elegido, y el momento que sigue lo publica el backend.
    if (done.value !== null) finish({ kind: "loaded", fileCount: done.value });
  };

  const consent = async (certificateId: string, useByDefault?: boolean) => {
    const stage = errand?.stage;
    if (errand === null || stage?.kind !== "consent") return;
    const certificate = stage.certificates.find((one) => one.id === certificateId);
    if (certificate === undefined) return;

    // El mismo contador que protege la lectura del documento, y por lo mismo:
    // consentir espera al backend, y un momento suyo que llegue mientras
    // tanto manda. Sin esto, el momento local que se publica al volver de la
    // orden pisaría el que el backend acaba de publicar.
    const arrival = arrivals;

    // `selectcert` no firma nada: la sede recibe la identidad y el trámite
    // termina ahí. El tramo que se enseña es el de entregar, que es el único
    // que hay.
    if (errand.operation === "selectcert") {
      move({ kind: "signing", certificate, phase: "returning" });
      const identified = await commands.identify(certificateId, useByDefault);
      if (arrival !== arrivals) return;
      finish(identified.ok ? { kind: "signed", document: null } : refusedBy(identified.failure));
      return;
    }

    signing = { certificate, document: stage.document, signs: stage.signs };
    move({ kind: "signing", certificate, phase: "signing" });
    if (stage.sha1ToAllow) await commands.allowSha1Once();
    const begun = await commands.beginSigning(certificateId, useByDefault);
    if (arrival !== arrivals) return;
    if (!begun.ok && (begun.failure.situation as string) === DECLINED) {
      finish({ kind: "cancelled", document: stage.document });
      return;
    }
    if (!begun.ok) {
      finish(stage.signs !== null ? refusedByTheBatch(begun.failure) : refusedBy(begun.failure));
      return;
    }
    await sign("");
  };

  const readBatchItem = async (item: LocalBatchItem) => {
    if (item.precalculatedHash) {
      return batchDocumentOf(item, NO_PREVIOUS_SIGNATURES, { kind: "none" });
    }
    const [previousSignatures, content] = await Promise.all([
      commands.previousSignatures(item.document),
      commands.readContent(item.document, item.detected),
    ]);
    return batchDocumentOf(item, previousSignatures, content);
  };

  const receive = async (view: SiteErrandView) => {
    const arrival = ++arrivals;
    // Un momento del backend manda sobre cualquier momento local: la sede ya
    // ha contestado, o el trámite ha cambiado de sitio.
    signing = null;
    if (view.stage.kind === "markingTheArea") {
      const pdf = await commands.openDocument(view.stage.document);
      if (arrival !== arrivals) return;
      publish({ ...errandOf(view), stage: { kind: "marking", pdf } });
      return;
    }
    if (view.stage.kind === "askingToSignTheLocalBatch") {
      const documents = await Promise.all(view.stage.items.map(readBatchItem));
      if (arrival !== arrivals) return;
      publish(errandOf(view, null, documents));
      consentWithoutAsking(view.stage);
      return;
    }
    if (view.stage.kind !== "askingToSign") {
      publish(errandOf(view));
      void openPortal(view.stage, arrival);
      consentWithoutAsking(view.stage);
      return;
    }
    const [described, previousSignatures, content] = await Promise.all([
      commands.describeDocument(view.stage.document),
      commands.previousSignatures(view.stage.document),
      commands.readContent(view.stage.document, view.stage.detected),
    ]);
    if (arrival !== arrivals) return;
    publish(errandOf(view, documentOf(described, view.stage, previousSignatures, content)));
    consentWithoutAsking(view.stage);
  };

  /** La sede eligió sola el único candidato y la persona lo permite en sus preferencias (ADR-0032). */
  const consentWithoutAsking = (stage: SiteStageView) => {
    if (!("withoutAsking" in stage) || !stage.withoutAsking || stage.alreadyChosen === null) return;
    void consent(stage.alreadyChosen);
  };

  /** El tramo de la firma a la sede: firmar y entregar. */
  const sign = async (secret = "") => {
    const held = signing;
    if (held === null) return;

    const arrival = arrivals;
    const signed = await commands.signWithPin(secret);
    // El rechazo que el backend enseña antes de contestar ya llegó como momento.
    if (arrival !== arrivals) return;
    if (!signed.ok) {
      const batch = held.signs !== null;
      finish(batch ? refusedByTheBatch(signed.failure) : refusedBy(signed.failure));
      return;
    }

    // El lote no tiene postfirma que pedir desde aquí: la orden de firma lo
    // hace entero —prefirma, `PK1` y postfirma— y vuelve con la sede ya servida.
    if (held.signs !== null) {
      finish({ kind: "batchSigned", signs: held.signs });
      return;
    }

    move({ kind: "signing", certificate: held.certificate, phase: "returning" });
    const handed = await commands.finishSigning();
    finish(handed.ok ? { kind: "signed", document: held.document } : refusedBy(handed.failure));
  };

  return {
    watch(onChange) {
      listener = onChange;
      const stop = commands.watch((view) => void receive(view));

      // La escucha se pone primero y el momento guardado se pide después: así
      // ningún momento se cuela entre las dos cosas. Y si mientras se leía ha
      // llegado uno por el evento, ese manda —`arrivals` lo delata—, porque el
      // guardado es por definición el mismo o más viejo.
      void commands.readErrand().then((view) => {
        if (view !== null && arrivals === 0) void receive(view);
      });

      return () => {
        listener = null;
        stop();
      };
    },

    followReaders: (onNews) => commands.followReaders(onNews),

    consent,

    async confirmSignatures() {
      if (errand?.stage.kind !== "confirming") return;
      // El momento que sigue lo publica el backend, que vuelve a validar con la
      // clave ya fijada: aquí no se adelanta ninguno. Y como la pantalla no
      // cambia mientras tanto, el contador es lo único que separa una segunda
      // pulsación del rechazo local que mataría el trámite vivo.
      const arrival = arrivals;
      const confirmed = await commands.confirmSignatures();
      if (arrival !== arrivals) return;
      if (!confirmed.ok) finish(refusedBy(confirmed.failure));
    },

    async markArea(area) {
      if (errand?.stage.kind !== "marking") return;
      // El consentimiento que sigue lo publica el backend; el contador separa
      // ese momento del desenlace local de un área obligatoria cancelada.
      const arrival = arrivals;
      const marked = await commands.markArea(area);
      if (arrival !== arrivals) return;
      if (!marked.ok) {
        finish(refusedBy(marked.failure));
        return;
      }
      if (!marked.value) finish({ kind: "cancelled", document: null });
    },

    async cancel() {
      const abandoned = documentInPlay(errand);
      const wasAnswering =
        errand !== null &&
        (errand.stage.kind === "consent" ||
          errand.stage.kind === "confirming" ||
          errand.stage.kind === "signing");
      signing = null;
      await commands.decline();
      // Decir que no a lo que se tenía delante **es un desenlace**, y se queda
      // en pantalla los quince segundos como los otros dos. Irse desde
      // cualquier otro momento —la espera, el callejón, «sin certificado»— no
      // es un desenlace sino marcharse, y entonces la ventana se cierra.
      if (wasAnswering) {
        finish({ kind: "cancelled", document: abandoned });
        return;
      }
      await commands.closeWindow();
    },

    close: () => commands.closeWindow(),

    lookAgain: () => commands.lookAgain(),

    async installCertificate() {
      // Instalar y volver a mirar son el mismo gesto desde aquí: quien acaba de
      // meter un `.p12` quiere seguir el trámite, no pulsar un segundo botón.
      // Cerrar el diálogo sin elegir nada deja la pantalla como estaba.
      if (await commands.installCertificate()) await commands.lookAgain();
    },

    installLocalCa: () => commands.installLocalCa(),

    dismissWarning: () => commands.dismissWarning(),

    expandWindow: (expanded) => commands.expandWindow(expanded),

    downloadDocument: (handle) => commands.downloadDocument(handle),

    downloadAll: () => commands.downloadAll(),

    openWith: (handle) => commands.openWith(handle),
  };
}
