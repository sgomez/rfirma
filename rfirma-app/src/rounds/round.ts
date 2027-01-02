//! La firma conjunta en el lado de la interfaz: lo que se crea, su avance, lo que se abre desde un enlace, los pasos de firmarlo y el puerto `RoundsBackend`, con su doble en memoria. Sin React.

import { classify } from "../errors/classify";
import type { SigningOrder } from "../signing/flow";
import type { PreviousSignaturesReport } from "../signing/previousSignatures";

/** Cómo organizaría la persona la de un PDF que se puede compartir: firmando, con ese nombre, o sin firmar. */
export type RoundOrganizer = { kind: "signing"; name: string } | { kind: "withoutSigning" };

/** Lo que se compartiría de un PDF que admite una, quepa o no; los tamaños, en bytes. */
export interface RoundSharing {
  organizer: RoundOrganizer;
  bytes: number;
  largest: number;
}

/** Una firma conjunta recién creada. */
export interface CreatedRound {
  /** El enlace, el mismo para todos. */
  link: string;
  /** Hasta cuándo sirve, en segundos desde 1970. */
  expiresAt: number;
}

/** Cuántos pasos de la creación van hechos. */
export interface RoundProgress {
  done: number;
  total: number;
}

/** Cómo va la firma de una persona. */
export type RoundSignerState = "pending" | "signing" | "signed";

/** Una persona de una firma conjunta. */
export interface RoundSigner {
  /** Su nombre, tal como lo escribió quien organiza. */
  name: string;
  organizer: boolean;
  state: RoundSignerState;
  /** La posición de su firma entre las del documento, si la hay. */
  signature: number | null;
}

/** Una firma conjunta abierta desde su enlace, tal como estaba al leerla. */
export interface SharedRound {
  /** Su asa, la misma para el mismo enlace. */
  id: string;
  documentName: string;
  signers: readonly RoundSigner[];
  /** Hasta cuándo se puede firmar, en segundos desde 1970. */
  expiresAt: number;
  expired: boolean;
  signatures: PreviousSignaturesReport;
}

/** Quién es la persona en una firma conjunta. */
export interface RoundParticipant {
  /** Su posición entre los firmantes, o `null` si hay que preguntarle. */
  signer: number | null;
  /** `false` en quien la organiza sin firmar. */
  signs: boolean;
  /** Si ese certificado ya ha firmado en ella. */
  signed: boolean;
}

/** Por dónde va la firma en una firma conjunta. */
export type RoundSigningStep = "waitingForTurn" | "signing" | "sending";

/** En qué ha quedado la firma y cómo va la firma conjunta tras ella. */
export interface RoundSigningResult {
  outcome: "signed" | "notCounted" | "unknown" | "someoneElseIsSigning" | "cancelled";
  round: SharedRound;
}

/** Una firma conjunta de las que recuerda este equipo y cómo iba la última vez que se supo. */
export interface RememberedRound {
  /** La misma asa que tiene al abrirla. */
  id: string;
  documentName: string;
  status: "awaitsYou" | "awaitsOthers" | "signedByAll" | "expired" | "noLongerShared";
  /** Cuántas firmas faltan. */
  missing: number;
  /** Si ha cambiado desde la última vez que se abrió. */
  news: boolean;
  /** Si la organiza la persona. */
  yours: boolean;
}

/** Si la organiza la persona y su enlace sigue vivo: mientras tanto no se quita de la lista. */
export function isStillSharedByYou({ yours, status }: RememberedRound): boolean {
  return yours && status !== "noLongerShared";
}

/** Alguien ha firmado en una que organiza la persona. */
export interface SomeoneSigned {
  id: string;
  documentName: string;
  name: string;
}

/** A una de la lista le faltaban firmas y ya no le falta ninguna. */
export interface CompletedRound {
  id: string;
  documentName: string;
}

/** Por qué no se ha sabido cómo va una: no hay conexión, o no se ha podido por otra causa. */
export type CheckTrouble = "offline" | "failed";

/** Cómo ha ido la consulta de una. */
export type CheckOutcome = "checked" | CheckTrouble;

/** Una consultada. */
export interface CheckedRound {
  id: string;
  outcome: CheckOutcome;
}

/** El PDF firmado por todos, ya en este equipo. */
export interface SavedRound {
  /** El asa del documento guardado. */
  id: string;
  name: string;
  path: string | null;
}

/** Si una orden ha fallado porque han dejado de compartirla. */
export function isNoLongerShared(thrown: unknown): boolean {
  return classify(thrown).situation === "roundLinkGone";
}

/** Por qué no se ha sabido cómo va una. */
export function whyNotChecked(thrown: unknown): CheckTrouble {
  return classify(thrown).situation === "driveUnreachable" ? "offline" : "failed";
}

/** Los que caben en una, contando a quien organiza si firma. */
export const MAX_SIGNERS = 10;

/** Quien crea y abre las firmas conjuntas. En `document`, `null` es el que se acaba de firmar. */
export interface RoundsBackend {
  /** Cómo la organizaría la persona y cuánto ocupa, o `null` si no se puede compartir. */
  organizer(document: string | null): Promise<RoundSharing | null>;
  /** La crea de la forma pedida en `organizerSigns`, o falla. */
  create(
    document: string | null,
    guests: readonly string[],
    organizerSigns: boolean,
    onProgress: (progress: RoundProgress) => void,
  ): Promise<CreatedRound>;
  /** Abre el programa de correo con el mensaje, sin destinatarios. */
  openMail(subject: string, message: string): Promise<void>;
  /** Abre la del enlace que haya en el texto pegado, sin reservar ni firmar nada. */
  open(text: string): Promise<SharedRound>;
  /** Las recordadas, primero las que esperan la firma de la persona. */
  list(): Promise<readonly RememberedRound[]>;
  /** Vuelve a abrir una recordada, sin su mensaje. */
  openAgain(id: string): Promise<SharedRound>;
  /** Lo que lleva el mensaje de una que organiza la persona, para volver a darlo. */
  shareAgain(id: string): Promise<CreatedRound>;
  /** Borra del Drive de quien organiza una suya, y la olvida. */
  stopSharing(id: string): Promise<void>;
  /** Pregunta dónde guardar el PDF firmado por todos; `null` si no se elige. */
  save(id: string): Promise<SavedRound | null>;
  /** Olvida una recordada, con su enlace. */
  forget(id: string): Promise<void>;
  /** Escucha las recordadas cada vez que alguna cambia, con quién ha firmado en las que organiza la persona y las recién completadas; devuelve con qué dejar de escuchar. */
  onChanged(
    listener: (
      rounds: readonly RememberedRound[],
      signed: readonly SomeoneSigned[],
      completed: readonly CompletedRound[],
    ) => void,
  ): () => void;
  /** Consulta ya todas las recordadas, o se une a la consulta en marcha. */
  check(): Promise<readonly CheckedRound[]>;
  /** Escucha cuándo empieza cada consulta, la pida quien la pida; devuelve con qué dejar de escuchar. */
  onChecking(listener: () => void): () => void;
  /** Escucha cómo ha ido cada consulta, haya cambios o no; devuelve con qué dejar de escuchar. */
  onChecked(listener: (rounds: readonly CheckedRound[]) => void): () => void;
  /** Vuelve a leer una abierta. */
  lookAgain(id: string): Promise<SharedRound>;
  /** Quién es la persona, con certificado o sin él, y la posición que haya elegido. */
  participant(
    id: string,
    certificate: string | null,
    chosen: number | null,
  ): Promise<RoundParticipant>;
  /** Firma como esa persona la que diga `order.document`; el PIN se pide con el turno ya tomado. */
  sign(
    order: SigningOrder,
    signer: number,
    onStep: (step: RoundSigningStep) => void,
  ): Promise<RoundSigningResult>;
  /** Deja de esperar el turno; `sign` contesta cuando ya está libre. */
  cancelSigning(id: string): Promise<void>;
  /** Mira si cuenta la firma que no se sabía si había llegado. */
  checkSignature(id: string): Promise<RoundSigningResult>;
}

/** Un doble que no ofrece ninguna mientras no se diga otra cosa. */
export function inMemoryRounds(overrides: Partial<RoundsBackend> = {}): RoundsBackend {
  return {
    organizer: async () => null,
    create: () => Promise.reject(new Error("no hay quien cree firmas conjuntas")),
    openMail: async () => {},
    open: () => Promise.reject(new Error("no hay quien abra firmas conjuntas")),
    list: async () => [],
    openAgain: () => Promise.reject(new Error("no hay quien abra firmas conjuntas")),
    shareAgain: () => Promise.reject(new Error("no hay ningún mensaje que volver a dar")),
    stopSharing: async () => {},
    save: async () => null,
    forget: async () => {},
    lookAgain: () => Promise.reject(new Error("no hay quien lea firmas conjuntas")),
    participant: async () => ({ signer: null, signs: true, signed: false }),
    sign: () => Promise.reject(new Error("no hay quien firme en firmas conjuntas")),
    cancelSigning: async () => {},
    checkSignature: () => Promise.reject(new Error("no hay ninguna firma por comprobar")),
    onChanged: () => () => {},
    check: async () => [],
    onChecking: () => () => {},
    onChecked: () => () => {},
    ...overrides,
  };
}
