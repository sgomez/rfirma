//! El puerto de consulta y medición de las señales del panel de estado, con su doble en memoria `memoryStatus` y el nombre en pantalla de cada sitio. Sin React.

import type { TFunction } from "i18next";
import { hasAReader, type ReaderStatus } from "../signing/certificate";
import { type BrowserStoreMark, browserStoreLabel, isBrowserStoreMark } from "../signing/storeMark";

export type Signal =
  "version" | "siteSignature" | "localCaCertificate" | "userCertificates" | "cardReader";

export type Verdict = "correct" | "attention" | "incorrect" | "notApplicable" | "checking";

type ActionKind = "repair" | "choice" | "link";

export type StoreBrand =
  BrowserStoreMark | "sharedChromium" | "nssdb" | "card" | "installed" | "windows" | "macos";

export interface StoreDetail {
  brand: StoreBrand;
  trusted: boolean;
}

/** El nombre del sitio en pantalla: uno solo, y lo comparten la tabla, el asistente y la retirada. */
export function storeBrandLabel(t: TFunction, brand: StoreBrand): string {
  if (isBrowserStoreMark(brand)) {
    return browserStoreLabel(brand);
  }
  switch (brand) {
    case "sharedChromium":
      return t("status.storeBrands.sharedChromium");
    case "nssdb":
      return t("status.storeBrands.nssdb");
    case "card":
      return t("status.storeBrands.card");
    case "installed":
      return t("status.storeBrands.installed");
    case "windows":
      return t("status.storeBrands.windows");
    case "macos":
      return t("status.storeBrands.macos");
  }
}

/** Un sitio y cuántos certificados firmables propios tiene. */
interface StoreCertificates {
  brand: StoreBrand;
  certificates: number;
}

/** Lo que cuelga de una señal: dónde se confía en la CA, cuántos certificados hay en cada sitio o cómo diagnosticar las sedes. */
export type SignalDetail =
  | { kind: "trust"; stores: StoreDetail[] }
  | { kind: "certificates"; stores: StoreCertificates[] }
  | { kind: "handlerDiagnosis"; desktopFile: string };

interface StatusAction {
  kind: ActionKind;
  target: string;
}

/** Candidata a firmar en sedes, para el desplegable de la señal `Firma en sedes`. */
interface SiteSignatureCandidate {
  id: string;
  name: string;
  selected: boolean;
}

export interface SignalRow {
  signal: Signal;
  value: string;
  verdict: Verdict;
  action: StatusAction | null;
  detail: SignalDetail | null;
  candidates: SiteSignatureCandidate[] | null;
  restartFirefoxNotice: boolean;
}

/** La fila del lector de tarjetas, que sale del estado en vivo y solo informa: no tenerlo no es un aviso. */
export function cardReaderRow(reader: ReaderStatus): SignalRow {
  const present = hasAReader(reader);
  return {
    signal: "cardReader",
    value: present ? "detected" : reader.kind === "noReader" ? "missing" : "unsupported",
    verdict: present ? "correct" : "notApplicable",
    action: null,
    detail: null,
    candidates: null,
    restartFirefoxNotice: false,
  };
}

/** Qué pasó al retirar algo propio de rFirma de un sitio del sistema. */
export type WithdrawalOutcome =
  { kind: "withdrawn" } | { kind: "wasNotThere" } | { kind: "failed"; reason: string };

/** Un almacén NSS con el resultado de retirar de él la CA local de rFirma. */
interface StoreWithdrawal {
  brand: StoreBrand;
  outcome: WithdrawalOutcome;
}

/** Resultado de retirar rFirma: el manejador de sedes y la CA local de cada almacén. */
export interface WithdrawalReport {
  handler: WithdrawalOutcome;
  stores: StoreWithdrawal[];
}

export interface StatusPort {
  /** Lee el estado actual de las señales de la instalación. */
  readStatus(): Promise<SignalRow[]>;
  /** Vuelve a comprobar el estado remidiendo contra los orígenes. */
  recheck(): Promise<SignalRow[]>;
  /** Mide la señal de versión, que `readStatus` deja en «Comprobando». */
  measureVersion(): Promise<SignalRow>;
  /** Mide la señal del certificado de rFirma, que `readStatus` deja en «Comprobando». */
  measureLocalCaCertificate(): Promise<SignalRow>;
  /** Instala el certificado de rFirma donde falte y vuelve a medir su señal. */
  installLocalCaCertificate(): Promise<SignalRow>;
  /**
   * Elige quién abre las sedes; si es rFirma, instala también su certificado. Devuelve las dos
   * filas que la elección vuelve a medir.
   */
  chooseSiteSignatureHandler(handlerId: string): Promise<SignalRow[]>;
  /**
   * Retira lo que rFirma dejó fuera de sus carpetas: el manejador de sedes y
   * la CA local de cada almacén NSS (ADR-0005). Con `previous`, `Reintentar`
   * solo vuelve a tocar lo que en él falló.
   */
  withdrawRfirma(previous: WithdrawalReport | null): Promise<WithdrawalReport>;
}

/** Mide la señal del certificado de rFirma si `readStatus` la dejó en «Comprobando». */
export async function withLocalCaCertificateMeasured(
  rows: SignalRow[],
  port: StatusPort,
): Promise<SignalRow[]> {
  const measuring = rows.some(
    (row) => row.signal === "localCaCertificate" && row.verdict === "checking",
  );
  if (!measuring) {
    return rows;
  }
  const measured = await port.measureLocalCaCertificate();
  return rows.map((row) => (row.signal === measured.signal ? measured : row));
}

/** Mide la señal de versión si `readStatus` la dejó en «Comprobando». */
export async function withVersionMeasured(
  rows: SignalRow[],
  port: StatusPort,
): Promise<SignalRow[]> {
  const measuring = rows.some((row) => row.signal === "version" && row.verdict === "checking");
  if (!measuring) {
    return rows;
  }
  const measured = await port.measureVersion();
  return rows.map((row) => (row.signal === measured.signal ? measured : row));
}

/**
 * Si el triángulo de aviso del botón de menú debe encenderse: regla propia,
 * no «alguna fila en Atención» (docs/design/cabecera.md, sección «El aviso»).
 * Solo enciende el certificado de rFirma ausente o a medias, y `Sin
 * configurar` en Firma en sedes; que las sedes abran otro programa es una
 * elección legítima, no una avería.
 */
export function hasMenuAttention(rows: SignalRow[]): boolean {
  return rows.some((row) => {
    if (row.signal === "localCaCertificate") {
      return row.verdict === "attention" || row.verdict === "incorrect";
    }
    if (row.signal === "siteSignature") {
      return row.verdict === "attention" && row.value === "";
    }
    return false;
  });
}

/** Doble en memoria para pruebas de la interfaz. */
export function memoryStatus(
  initialRows: SignalRow[] = [
    {
      signal: "version",
      value: "0.4.1",
      verdict: "correct",
      action: null,
      detail: null,
      candidates: null,
      restartFirefoxNotice: false,
    },
  ],
  recheckRows?: SignalRow[],
  installedRow?: SignalRow,
  chosenRows?: SignalRow[],
  withdrawalReport?: WithdrawalReport,
  measuredRow?: SignalRow,
  measuredVersionRow?: SignalRow,
): StatusPort {
  let rows = [...initialRows];
  return {
    readStatus: async () => rows,
    recheck: async () => {
      if (recheckRows) {
        rows = [...recheckRows];
      }
      return rows;
    },
    measureVersion: async () => {
      const measured = measuredVersionRow ?? checkingVersion();
      rows = rows.map((row) => (row.signal === measured.signal ? measured : row));
      return measured;
    },
    measureLocalCaCertificate: async () => {
      const measured = measuredRow ?? checkingLocalCaCertificate();
      rows = rows.map((row) => (row.signal === measured.signal ? measured : row));
      return measured;
    },
    installLocalCaCertificate: async () => {
      const installed = installedRow ?? checkingLocalCaCertificate();
      rows = rows.map((row) => (row.signal === installed.signal ? installed : row));
      return installed;
    },
    chooseSiteSignatureHandler: async () => {
      const chosen = chosenRows ?? [];
      rows = rows.map((row) => chosen.find((updated) => updated.signal === row.signal) ?? row);
      return chosen;
    },
    withdrawRfirma: async () => withdrawalReport ?? { handler: { kind: "withdrawn" }, stores: [] },
  };
}

function checkingLocalCaCertificate(): SignalRow {
  return {
    signal: "localCaCertificate",
    value: "",
    verdict: "checking",
    action: null,
    detail: null,
    candidates: null,
    restartFirefoxNotice: false,
  };
}

function checkingVersion(): SignalRow {
  return {
    signal: "version",
    value: "",
    verdict: "checking",
    action: null,
    detail: null,
    candidates: null,
    restartFirefoxNotice: false,
  };
}
