//! La Firma en lote en el lado de la interfaz: la lista revisada tal como cruza, lo que dice su «Guardar en», el puerto `MassSigningBackend` y su doble en memoria. Sin React.

import type { NamedFailure } from "../errors/classify";
import type { PageSet } from "../placement/pageSets";
import type { Destination } from "./destination";
import type { SigningOrder } from "./flow";

/** Los dos gestos del diálogo con que entra la Firma en lote. */
export type MassSigningGesture = "files" | "folder";

/** En qué punto está la Firma en lote. */
type MassSigningPhase = "reviewing" | "signing" | "finished";

/** Un documento de la lista y su estado antes del PIN. */
export interface MassSigningRow {
  /** El asa con la que se lee el documento para la plantilla. */
  id: string;
  name: string;
  /** La carpeta que entró y el camino dentro de ella, o `null` si entró suelto. */
  folder: string | null;
  /** Cuántas páginas tiene, o `null` si no se sabe. */
  pages: number | null;
  /** Por qué sale de la lista sin firmar. */
  refusal: NamedFailure | null;
  previousSignatures: boolean;
  /** Si las páginas de la firma visible no se resuelven en él. */
  pagesUnresolved: boolean;
  /** Si va marcado para firmarse; uno rechazado nunca. */
  included: boolean;
}

/** Dónde cae la Firma en lote. */
interface MassSigningDestination {
  /** El nombre de la carpeta de destino. */
  folder: string;
  /** Por qué no vale la carpeta de destino. */
  refusal: NamedFailure | null;
  /** Cuántos documentos caen junto a su original y no en la carpeta. */
  besideTheOriginals: number;
  /** Si entró una carpeta, cuya estructura se reproduce en el destino. */
  folderEntered: boolean;
}

/** La lista de la Firma en lote tal como se revisa antes del PIN. */
export interface MassSigningList {
  phase: MassSigningPhase;
  documents: readonly MassSigningRow[];
  /** Cuántos ficheros se saltaron por no ser PDF. */
  skipped: number;
  withPreviousSignatures: number;
  destination: MassSigningDestination;
}

/** Lo que pasó con un documento de la lista al firmar. */
export interface MassSigningOutcome {
  id: string;
  /** El nombre del fichero firmado; `null` si no se firmó. */
  signedName: string | null;
  /** La carpeta donde quedó, contada desde el destino. */
  signedFolder: string | null;
  /** Por qué no se firmó; `cancelled` es lo que dejó «Detener». */
  failure: NamedFailure | null;
  withoutVisibleSignature: boolean;
}

/** Un documento más que sale de la Firma en lote en marcha, y cuántos van. */
export interface MassSigningProgress {
  position: number;
  total: number;
  outcome: MassSigningOutcome;
}

/** El resultado de la Firma en lote, con el recuento que enseña el panel. */
export interface MassSigningReport {
  documents: readonly MassSigningOutcome[];
  signed: number;
  unsigned: number;
  withoutVisibleSignature: number;
  skipped: number;
  stopped: boolean;
}

/** Quien lleva la lista de la Firma en lote en el backend. */
export interface MassSigningBackend {
  /** Añade los PDF elegidos con el diálogo de ficheros; `null` si se cerró. */
  chooseFiles(): Promise<MassSigningList | null>;
  /** Añade los PDF de la carpeta elegida; `null` si se cerró. */
  chooseFolder(): Promise<MassSigningList | null>;
  /** Añade lo último soltado en la ventana. */
  addDropped(): Promise<MassSigningList>;
  /** La lista revisada contra las páginas de la firma visible. */
  review(pages: PageSet | null): Promise<MassSigningList>;
  /** Marca o desmarca esos documentos y devuelve la lista revisada contra las páginas. */
  mark(ids: readonly string[], included: boolean, pages: PageSet | null): Promise<MassSigningList>;
  /** Devuelve la lista a revisar con solo los sin firmar marcados, y la revisa contra las páginas. */
  retry(pages: PageSet | null): Promise<MassSigningList>;
  /** Elige la carpeta de salida de esta firma, sin tocar la preferencia; `null` si se cerró. */
  chooseDestination(pages: PageSet | null): Promise<MassSigningList | null>;
  /** Vacía la lista. */
  restart(): Promise<MassSigningList>;
  /** Firma la lista con un solo PIN y devuelve el resultado; cada documento avisa antes por `onProgress`. */
  sign(order: SigningOrder): Promise<MassSigningReport>;
  /** Escucha cada documento que sale de la firma en marcha; devuelve con qué dejar de escuchar. */
  onProgress(listener: (progress: MassSigningProgress) => void): () => void;
  /** Pide detener: el documento en curso termina y los pendientes quedan sin firmar. */
  stop(): Promise<void>;
  /** Abre la carpeta donde están los firmados. */
  openDestination(): Promise<void>;
  /** Escucha cuándo lo soltado en la ventana es para la Firma en lote; devuelve con qué dejar de escuchar. */
  onDropped(listener: () => void): () => void;
}

/** Lo que entra por cada gesto del doble. */
interface MassSigningEntries {
  files?: readonly MassSigningRow[];
  folder?: readonly MassSigningRow[];
  dropped?: readonly MassSigningRow[];
  skipped?: number;
  destination?: MassSigningDestination;
  /** El destino que sale al elegir la carpeta de salida; sin él se cierra el diálogo. */
  chosenDestination?: MassSigningDestination;
  /** Qué filas no resuelven las páginas dadas. */
  unresolved?: (row: MassSigningRow, pages: PageSet | null) => boolean;
  /** Cómo firma el doble; por omisión firma de uno en uno todo lo admitido. */
  sign?: (
    order: SigningOrder,
    progress: (progress: MassSigningProgress) => void,
  ) => Promise<MassSigningReport>;
}

/** El doble con el que además se suelta en la ventana y se ve qué páginas se revisaron. */
export interface InMemoryMassSigning extends MassSigningBackend {
  drop(): void;
  readonly reviewed: readonly (PageSet | null)[];
  readonly signed: readonly SigningOrder[];
  readonly stops: number;
  /** Cuántas veces se pidió reintentar. */
  readonly retries: number;
  readonly opened: number;
  /** Cuántas veces se pidió elegir la carpeta de salida. */
  readonly destinationChoices: number;
  /** Lo que se pidió marcar o desmarcar, en orden. */
  readonly marks: readonly { ids: readonly string[]; included: boolean }[];
  /** Los ids de lo que se firmó en cada firma por omisión del doble. */
  readonly signedIds: readonly string[];
}

/** El resultado de un documento firmado sin más. */
export function signedOutcome(id: string, name: string): MassSigningOutcome {
  return {
    id,
    signedName: name,
    signedFolder: null,
    failure: null,
    withoutVisibleSignature: false,
  };
}

/** El resultado de un documento que sale sin firmar; `cancelled` es lo que deja «Detener». */
export function unsignedOutcome(
  id: string,
  situation: NamedFailure["situation"],
  detail = situation,
): MassSigningOutcome {
  return {
    id,
    signedName: null,
    signedFolder: null,
    failure: { situation, detail, attemptsLeft: null },
    withoutVisibleSignature: false,
  };
}

/** El recuento de un resultado a partir de lo que pasó con cada documento. */
export function reportOf(
  documents: readonly MassSigningOutcome[],
  extra: { skipped?: number; stopped?: boolean } = {},
): MassSigningReport {
  const signed = documents.filter((one) => one.failure === null).length;
  return {
    documents,
    signed,
    unsigned: documents.length - signed,
    withoutVisibleSignature: documents.filter((one) => one.withoutVisibleSignature).length,
    skipped: extra.skipped ?? 0,
    stopped: extra.stopped ?? false,
  };
}

const BESIDE_NOTHING: MassSigningDestination = {
  folder: "Documentos",
  refusal: null,
  besideTheOriginals: 0,
  folderEntered: false,
};

/** La Firma en lote sin Tauri: cada gesto añade sus filas, sin repetir las que ya estaban. */
export function inMemoryMassSigning(entries: MassSigningEntries = {}): InMemoryMassSigning {
  let rows: MassSigningRow[] = [];
  const marks: { ids: readonly string[]; included: boolean }[] = [];
  const signedIds: string[] = [];
  let pages: PageSet | null = null;
  const reviewed: (PageSet | null)[] = [];
  const listeners = new Set<() => void>();
  const progressListeners = new Set<(progress: MassSigningProgress) => void>();
  const signed: SigningOrder[] = [];
  let stops = 0;
  let retries = 0;
  let lastReport: MassSigningReport | null = null;
  let opened = 0;
  let destinationChoices = 0;
  let destination = entries.destination ?? BESIDE_NOTHING;
  const unresolved = entries.unresolved ?? ((row: MassSigningRow) => row.pagesUnresolved);
  const listed = (): MassSigningList => {
    const documents = rows.map((row) => ({ ...row, pagesUnresolved: unresolved(row, pages) }));
    return {
      phase: "reviewing",
      documents,
      skipped: rows.length === 0 ? 0 : (entries.skipped ?? 0),
      withPreviousSignatures: documents.filter((row) => row.previousSignatures).length,
      destination,
    };
  };
  const adding = (added: readonly MassSigningRow[] = []) => {
    const fresh = added.filter((row) => !rows.some((one) => one.id === row.id));
    rows = [...rows, ...fresh.map((row) => ({ ...row, included: row.refusal === null }))];
    return listed();
  };
  const everyone = async (order: SigningOrder): Promise<MassSigningReport> => {
    signed.push(order);
    const included = rows.filter((row) => row.included);
    signedIds.push(...included.map((row) => row.id));
    const outcomes = included.map((row) => signedOutcome(row.id, row.name));
    outcomes.forEach((outcome, index) => {
      for (const listener of [...progressListeners]) {
        listener({ position: index + 1, total: outcomes.length, outcome });
      }
    });
    lastReport = reportOf(outcomes, { skipped: entries.skipped });
    return lastReport;
  };
  return {
    reviewed,
    signed,
    marks,
    signedIds,
    get stops() {
      return stops;
    },
    get retries() {
      return retries;
    },
    get destinationChoices() {
      return destinationChoices;
    },
    get opened() {
      return opened;
    },
    sign: (order) => {
      const own = entries.sign;
      if (!own) return everyone(order);
      signed.push(order);
      return own(order, (progress) => {
        for (const listener of [...progressListeners]) listener(progress);
      }).then((report) => {
        lastReport = report;
        return report;
      });
    },
    onProgress: (listener) => {
      progressListeners.add(listener);
      return () => progressListeners.delete(listener);
    },
    stop: async () => {
      stops += 1;
    },
    openDestination: async () => {
      opened += 1;
    },
    chooseFiles: async () => (entries.files ? adding(entries.files) : null),
    chooseFolder: async () => {
      const chosen = entries.folder ?? entries.files;
      return chosen ? adding(chosen) : null;
    },
    addDropped: async () => adding(entries.dropped),
    review: async (next) => {
      pages = next;
      reviewed.push(next);
      return listed();
    },
    mark: async (ids, included, next) => {
      marks.push({ ids, included });
      pages = next;
      rows = rows.map((row) =>
        ids.includes(row.id) && row.refusal === null ? { ...row, included } : row,
      );
      return listed();
    },
    retry: async (next) => {
      retries += 1;
      pages = next;
      const unsigned = new Set(
        (lastReport?.documents ?? []).filter((one) => one.failure !== null).map((one) => one.id),
      );
      rows = rows.map((row) => ({ ...row, included: unsigned.has(row.id) }));
      return listed();
    },
    chooseDestination: async (next) => {
      destinationChoices += 1;
      if (!entries.chosenDestination) return null;
      pages = next;
      destination = entries.chosenDestination;
      return listed();
    },
    restart: async () => {
      rows = [];
      return listed();
    },
    onDropped: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    drop: () => {
      for (const listener of [...listeners]) listener();
    },
  };
}

/** Lo que dice «Guardar en» de la lista: junto a cada original si todos caen allí, la carpeta de destino si no. */
export function batchDestinationOf(
  list: MassSigningList,
  labels: { besideEach: string; signedName: string; signedNameInFolder: string },
): Destination {
  const admitted = list.documents.filter((row) => row.refusal === null).length;
  const { besideTheOriginals, folder, folderEntered, refusal } = list.destination;
  const beside = besideTheOriginals > 0 && besideTheOriginals === admitted;
  return {
    folder: beside ? labels.besideEach : folder,
    name: beside || !folderEntered ? labels.signedName : labels.signedNameInFolder,
    writable: beside || refusal === null,
  };
}

/** Las páginas del más largo de los que se pueden firmar, o `null` si no se sabe de ninguno. */
export function longestOf(list: MassSigningList | null): number | null {
  const pages = (list?.documents ?? []).flatMap((row) =>
    row.refusal === null && row.pages !== null ? [row.pages] : [],
  );
  return pages.length === 0 ? null : Math.max(...pages);
}
