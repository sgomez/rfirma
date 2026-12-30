//! El certificado en el lado de la interfaz: su estado, las dos líneas de su fila, el orden y el agrupado del desplegable, y el puerto `CertificateStore`.
/**
 * Es el reflejo de `pkcs11::certificate` del backend: la interfaz **no lee
 * DER**, no calcula caducidades y no habla con el token. Recibe el titular, el
 * DNI y el estado ya decididos, porque quien sabe leer un X.509 es el módulo de
 * Rust y una segunda lectura en TypeScript sería otra verdad sobre lo mismo.
 */

import type { TFunction } from "i18next";
import type { NamedFailure } from "../errors/classify";
import { type BrowserStoreMark, browserStoreLabel, isBrowserStoreMark } from "./storeMark";

/**
 * En qué estado está el certificado, decidido **antes** de pedir el PIN.
 *
 * Los cinco valores son las cinco variantes de `CertificateStatus` en Rust, con
 * los mismos nombres. `revoked` no lo produce el módulo PKCS#11 —comprobar la
 * revocación es hablar con el OCSP— pero tiene sitio aquí para que ese
 * resultado no acabe disfrazado de fallo del token.
 */
export type CertificateStatus =
  /** `notAfter` en segundos desde la época: cuándo deja de estar en vigor. */
  | { kind: "valid"; notAfter: number }
  /** `notAfter` en segundos desde la época, como lo da el backend. */
  | { kind: "expired"; notAfter: number }
  /** `notBefore` en segundos desde la época. */
  | { kind: "notYetValid"; notBefore: number }
  | { kind: "revoked"; reason: string }
  /**
   * Por qué el DER no se pudo leer, **en las palabras del decodificador**.
   *
   * Cruza con su carga desde `pkcs11::certificate` igual que `expired` y
   * `revoked`: sin ella, `refusalFor` acababa fabricando la prosa del detalle
   * justo en el hueco que se reserva al texto original crudo, y el
   * informe de fallo perdía lo único que servía para diagnosticarlo.
   */
  | { kind: "unreadable"; detail: string };

/**
 * De qué clase es el almacén de donde salió el certificado.
 *
 * `installed` es el Almacén de rFirma, donde va el `.p12` que se instala desde
 * Preferencias fuera de macOS.
 *
 * Cruza la frontera como **clase en inglés** y nunca como texto ya escrito ni
 * como ruta: el rótulo lo pone el catálogo de esta ventana, igual que hace con
 * la `situation` de un fallo. Un nombre compuesto en Rust se saltaría los
 * catálogos y saldría en castellano en la versión en inglés.
 */
type CertificateStoreClass =
  | "dnie"
  | "card"
  | "sharedChromium"
  | "nssdb"
  | "installed"
  | "windows"
  | "macos"
  | BrowserStoreMark;

type CertificateCapacity = "personal" | "representative" | "entitySeal";

/** Un certificado elegible, con lo justo para pintarlo y para firmar con él. */
export interface Certificate {
  /**
   * El **asa** que acuñó el backend al listar, sin significado aquí.
   *
   * Es lo que identifica la fila, y no la etiqueta: las etiquetas se repiten
   * —dos claves con el mismo `CKA_LABEL` en un perfil de Firefox, dos
   * `FNMT-GEMELO-99999999R` en el token de pruebas— así que buscando por
   * etiqueta se firmaba siempre con el primero de los dos. La referencia
   * entera no puede cruzar: lleva la ruta del módulo y el `configdir` del
   * perfil (ADR-0011).
   */
  id: string;
  /** El `CKA_LABEL` del objeto dentro del token. Se enseña, no identifica. */
  label: string;
  /**
   * El `CN` del subject, tal cual: en un certificado de persona física de la
   * FNMT viene en orden «APELLIDO1 APELLIDO2 NOMBRE», no «nombre y apellidos».
   */
  holderName: string;
  /** El `CN` tal y como lo estampa la firma visible: con el identificador enmascarado. */
  stampedSigner: string;
  /** Nombre de pila del RDN `GN`, o vacío si el certificado no lo trae. */
  givenName: string;
  /** Los apellidos del RDN `SN`, o vacío si el certificado no lo trae. */
  surname: string;
  /**
   * El DNI o NIE **en claro**, tal cual viene del RDN `serialNumber`. La
   * máscara del recuadro la aplica Rust al componer `layer2Text`; aquí
   * se enseña tal cual, porque el panel dice con qué identidad se firma y no es
   * el recuadro que se estampa en el PDF.
   */
  idNumber: string;
  /** El NIF de la entidad representada, si el certificado la lleva. */
  organizationIdentifier: string | null;
  /** El nombre de la entidad representada, o nada si el certificado no es de representante. */
  entityName: string | null;
  /** En calidad de qué firma su titular, decidido por el backend. */
  capacity: CertificateCapacity;
  /** La autoridad emisora. */
  issuer: string;
  /** Número de serie del certificado. */
  certificateSerialNumber: string;
  /**
   * Todos los almacenes donde está esta misma copia, por orden de preferencia.
   * No es adorno: el mismo certificado en el perfil de Firefox y en
   * `~/.pki/nssdb` es indistinguible sin él, y quien tiene tres iguales no
   * puede elegir a ciegas.
   */
  stores: readonly CertificateStoreClass[];
  status: CertificateStatus;
  /**
   * Si es **el que se usó la última vez**, y por tanto el que viene ya puesto
   * en el desplegable al arrancar.
   *
   * Lo decide el backend y no esta ventana, porque lo que se recordó son
   * coordenadas del token —módulo, etiqueta, `CKA_ID`, perfil— y ninguna de
   * ellas puede cruzar la frontera (ADR-0011). Aquí solo llega marcada la fila.
   *
   * Con el certificado recordado fuera del token no viene marcada **ninguna**,
   * y entonces el panel arranca en «Sin certificado» sin decir nada: no es un
   * error, es que no está (ADR-0010).
   */
  remembered: boolean;
  /** Si es el certificado por defecto en las sedes (ADR-0010). */
  siteDefault: boolean;
  /** Si es el que `sticky` fijó en la sesión de sede en curso (ADR-0010). */
  stuck: boolean;
  /** Si rFirma lo instaló desde un `.p12`: Preferencias solo enseña y quita estos. */
  installed: boolean;
}

/**
 * Si se puede firmar con él. Lo mira el recorrido **antes** de abrir el diálogo
 * del PIN: pedir el secreto que desbloquea la clave para luego fallar por una
 * fecha que ya se conocía es hacer teclear un PIN para nada.
 */
export function isUsable(status: CertificateStatus): boolean {
  return status.kind === "valid";
}

/** Primera línea de la fila: la entidad y su NIF si es de representante, el titular si no. */
export function certificateHeadline(certificate: Certificate): string {
  if (certificate.capacity !== "representative" || certificate.entityName == null) {
    return certificate.holderName;
  }
  return certificate.organizationIdentifier == null
    ? certificate.entityName
    : `${certificate.entityName} · ${withoutSemanticsPrefix(certificate.organizationIdentifier)}`;
}

/** Segunda línea de la fila, completa. */
export function certificateSubtitle(certificate: Certificate, t: TFunction): string {
  const idNumber = withoutSemanticsPrefix(certificate.idNumber);
  switch (certificate.capacity) {
    case "representative":
      return t("panel.certificate.onBehalfOf", {
        holder: representativeName(certificate),
        idNumber,
      });
    case "entitySeal":
      return t("panel.certificate.entitySeal", { idNumber });
    case "personal":
      return t("panel.certificate.personalCapacity", { idNumber });
  }
}

/** Versión corta de la segunda línea, para la caja cerrada. */
export function certificateCompactSubtitle(certificate: Certificate, t: TFunction): string {
  return certificate.capacity === "representative"
    ? t("panel.certificate.onBehalfOfShort", { holder: representativeName(certificate) })
    : certificateSubtitle(certificate, t);
}

function representativeName(certificate: Certificate): string {
  const name = [certificate.givenName, certificate.surname].filter(Boolean).join(" ");
  return name === "" ? certificate.holderName : name;
}

/** «IDCES-99999999R» → «99999999R»: quita el tipo y el país de la ETSI EN 319 412-1. */
function withoutSemanticsPrefix(identifier: string): string {
  return identifier.replace(/^[A-Z]{3}[A-Z]{2}-/, "");
}

/** Los certificados, ya separados en los dos grupos que enseña el desplegable. */
export interface CertificateGroups {
  /** Los que se pueden usar para firmar, arriba. */
  readonly available: readonly Certificate[];
  /**
   * Caducados, todavía no válidos, no leídos o —el día que se empiece a
   * comprobar la revocación— revocados: cualquier motivo por el que no
   * se puede firmar con ellos cae en el mismo grupo, abajo.
   */
  readonly unusable: readonly Certificate[];
}

/** Alfabético en castellano, con acentos y «ñ» donde toca. */
const holderCollator = new Intl.Collator("es", { sensitivity: "base" });

function firstStoreKey(certificate: Certificate): string {
  const first = certificate.stores[0];
  if (first === undefined) {
    return "";
  }
  return isBrowserStoreMark(first) ? browserStoreLabel(first) : first;
}

function byHeadlineThenStore(a: Certificate, b: Certificate): number {
  return (
    holderCollator.compare(certificateHeadline(a), certificateHeadline(b)) ||
    holderCollator.compare(firstStoreKey(a), firstStoreKey(b))
  );
}

/**
 * Agrupa y ordena los certificados para el desplegable: los usables arriba,
 * los que no lo son abajo, y dentro de cada grupo alfabético por primera
 * línea, desempatando por almacén. Es una función pura y sin
 * locale implícito de sistema —el `Intl.Collator` fija «es»— para que el
 * orden no dependa de dónde corre la aplicación.
 */
export function groupCertificates(certificates: readonly Certificate[]): CertificateGroups {
  const available: Certificate[] = [];
  const unusable: Certificate[] = [];
  for (const certificate of certificates) {
    (isUsable(certificate.status) ? available : unusable).push(certificate);
  }
  available.sort(byHeadlineThenStore);
  unusable.sort(byHeadlineThenStore);
  return { available, unusable };
}

/** El que la sede trae puesto: el fijado en la sesión, si no el de por defecto, y si no el único utilizable. */
export function sitePreselection(certificates: readonly Certificate[]): Certificate | null {
  const { available } = groupCertificates(certificates);
  return (
    available.find((certificate) => certificate.stuck) ??
    available.find((certificate) => certificate.siteDefault) ??
    (available.length === 1 ? available[0] : undefined) ??
    null
  );
}

/** «06/2027»: mes y año de caducidad, sin traducir su formato. */
export function expiryMonthYear(notAfter: number): string {
  const date = new Date(notAfter * 1000);
  return `${String(date.getMonth() + 1).padStart(2, "0")}/${date.getFullYear()}`;
}

/** El certificado por defecto en las sedes: ninguno, el encontrado o uno guardado que no está en ningún almacén. */
export type SiteDefault =
  | { kind: "unset" }
  | { kind: "found"; certificate: Certificate }
  | { kind: "notFound" };

/** Leer, poner y quitar el certificado por defecto en las sedes. */
export interface SiteDefaultStore {
  readSiteDefault(): Promise<SiteDefault>;
  /** Pone por defecto el certificado de esa fila, por su asa. */
  chooseSiteDefault(id: string): Promise<void>;
  forgetSiteDefault(): Promise<void>;
}

/** El doble en memoria: lo elegido se busca por su asa entre `certificates`. */
export function inMemorySiteDefault(
  initial: SiteDefault = { kind: "unset" },
  certificates: readonly Certificate[] = [],
): SiteDefaultStore {
  let saved = initial;
  return {
    readSiteDefault: async () => saved,
    chooseSiteDefault: async (id) => {
      const certificate = certificates.find((one) => one.id === id);
      saved = certificate === undefined ? { kind: "notFound" } : { kind: "found", certificate };
    },
    forgetSiteDefault: async () => {
      saved = { kind: "unset" };
    },
  };
}

/**
 * De dónde salen los certificados del token. Es un puerto por lo mismo que lo
 * son el selector de documentos y el origen del PDF: quien habla con PKCS#11 es
 * el backend, y la ventana no conoce a Tauri.
 */
export interface CertificateStore extends SiteDefaultStore {
  /** Los certificados que hay ahora mismo en los tokens conectados. */
  list(): Promise<readonly Certificate[]>;
  /**
   * Mete un `.p12` en rFirma y responde si quedó instalado alguno.
   *
   * **El backend abre el selector de ficheros y, con el elegido, pide su
   * contraseña**: esta pantalla nunca la ve ni la teclea. `false` es haber
   * cerrado el selector, o el diálogo de la contraseña, sin elegir ni
   * instalar nada, que no es un fallo: deja la lista como estaba. Rechaza
   * cuando el fichero no se puede abrir o cuando su clave no es RSA ni
   * de curva elíptica.
   */
  install(): Promise<boolean>;
  /** Vuelve a listar solo los almacenes que no son de tarjeta; las tarjetas las cubre el vigilante de lectores. */
  listOtherThanCards(): Promise<readonly Certificate[]>;
  /** Quita un `.p12` instalado, por el asa de su fila. */
  remove(id: string): Promise<void>;
  /** Vacía el Almacén de rFirma entero, ya confirmado por la persona (ADR-0034). */
  emptyStore(): Promise<void>;
  /** Escucha las noticias de los lectores de tarjetas hasta que se llame a lo que devuelve. */
  followReaders(onNews: (news: ReaderNews) => void): () => void;
}

/** Lo que resume a los lectores de tarjetas: el más avanzado de todos, y «sin lector» si no hay ninguno. */
export type ReaderStatus =
  | { kind: "unavailable" }
  | { kind: "noReader" }
  | { kind: "noCard" }
  | { kind: "reading" }
  | { kind: "dnieReady" }
  | { kind: "cardReady" }
  | { kind: "legacyDnie" }
  | { kind: "burnedDnie" }
  | { kind: "unreadable" };

/** Si el estado habla de un lector que hay; `noReader` y `unavailable` no. */
export function hasAReader(
  reader: ReaderStatus,
): reader is Exclude<ReaderStatus, { kind: "noReader" | "unavailable" }> {
  return reader.kind !== "noReader" && reader.kind !== "unavailable";
}

/** Lo que dice una ventana mientras no sabe nada: esta versión no vigila lectores. */
export const UNAVAILABLE_READER: ReaderStatus = { kind: "unavailable" };

/** Lo que llega al cambiar un lector o una tarjeta: el estado y, si ha cambiado, la lista entera. */
export interface ReaderNews {
  reader: ReaderStatus;
  certificates: readonly Certificate[] | null;
}

/**
 * Un almacén vacío: ni token ni orden de por medio.
 *
 * Quien habla con PKCS#11 es `tauriCertificateStore`; esto queda
 * como doble para pintar la ventana sin backend, que es el estado «Sin
 * certificado» de la ficha.
 */
export function emptyCertificateStore(): CertificateStore {
  return {
    ...inMemorySiteDefault(),
    list: async () => [],
    listOtherThanCards: async () => [],
    install: async () => false,
    remove: async () => {},
    emptyStore: async () => {},
    followReaders: () => () => {},
  };
}

/**
 * Los que se instalaron en rFirma desde un `.p12`, que son los únicos que
 * Preferencias enseña y los únicos que se pueden quitar. En macOS el `.p12`
 * se instala en el llavero, y el backend marca solo los que puso rFirma.
 *
 * El orden es el mismo del desplegable —alfabético por primera línea— para
 * que la misma persona salga en el mismo sitio en las dos pantallas, y **los
 * caducados no se caen**: que desaparezca no le explica nada a quien lo instaló.
 */
export function installedCertificates(
  certificates: readonly Certificate[],
): readonly Certificate[] {
  return certificates.filter((certificate) => certificate.installed).sort(byHeadlineThenStore);
}

/**
 * En qué punto está la elección del certificado. Son los estados de la ficha;
 * «Listo» es `chosen` con un certificado en vigor.
 *
 * `failed` es el aterrizaje del rechazo: sin él la búsqueda que falla
 * no tenía dónde caer y la ficha se quedaba en `loading` para siempre. No es lo
 * mismo que `empty` —«no hay ninguno» y «no he podido buscarlos» son cosas
 * distintas— y por eso son dos estados y no un booleano dentro de uno.
 */
export type CertificateState =
  | { kind: "loading" }
  | { kind: "empty" }
  | { kind: "failed"; failure: NamedFailure }
  /**
   * Hay certificados y **ninguno elegido**, que es lo que pasa la primera vez
   * con varios: el selector dice «Elige un certificado» y el botón de firmar
   * sigue apagado. Elegir con qué identidad se firma un documento con validez
   * jurídica no lo hace la aplicación por su cuenta.
   */
  | { kind: "unchosen"; certificates: readonly Certificate[] }
  /**
   * Uno elegido, **y los demás al lado**: el desplegable los sigue listando,
   * porque cambiar de certificado es abrirlo otra vez y no un botón aparte.
   */
  | { kind: "chosen"; certificate: Certificate; certificates: readonly Certificate[] };

/** La sección del certificado: su estado y las tres cosas que se hacen con él. */
export interface CertificateSection {
  state: CertificateState;
  /** Lo que dice la línea del lector, bajo el selector. */
  reader: ReaderStatus;
  /** El último fallo al instalar un `.p12` desde el panel, `null` si no hay. */
  installFailure: NamedFailure | null;
  /** Instala un `.p12` en rFirma; cancelar no es un fallo. */
  install: () => void | Promise<void>;
  /** Cuál se elige en el desplegable. */
  choose: (certificate: Certificate) => void;
  /** Vuelve a buscar los certificados, que es también cambiar de módulo. */
  lookAgain: () => void | Promise<void>;
}

/** Lo elegido sigue si su tarjeta sigue; sin elegido, se elige el recordado que acaba de llegar. */
export function keptAcrossTheReader(
  previous: CertificateState,
  found: readonly Certificate[],
): CertificateState {
  if (found.length === 0) return { kind: "empty" };
  if (previous.kind === "chosen") {
    const still = found.find((one) => one.id === previous.certificate.id);
    return still === undefined
      ? { kind: "unchosen", certificates: found }
      : { kind: "chosen", certificate: still, certificates: found };
  }
  const before = previous.kind === "unchosen" ? previous.certificates : [];
  const arrived = found.find(
    (one) => one.remembered && isUsable(one.status) && !before.some((known) => known.id === one.id),
  );
  return arrived === undefined
    ? { kind: "unchosen", certificates: found }
    : { kind: "chosen", certificate: arrived, certificates: found };
}
