//! La firma conjunta en el lado de la interfaz: lo que se crea, su avance, lo que se abre desde un enlace y el puerto `RoundsBackend`, con su doble en memoria. Sin React.

import type { PreviousSignaturesReport } from "../signing/previousSignatures";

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
  /** Si la organiza la persona: entonces no se quita de la lista. */
  yours: boolean;
}

/** Alguien ha firmado en una que organiza la persona. */
export interface SomeoneSigned {
  id: string;
  documentName: string;
  name: string;
}

/** Quien organiza y nueve más. */
export const MAX_GUESTS = 9;

/** Quien crea y abre las firmas conjuntas. En `document`, `null` es el que se acaba de firmar. */
export interface RoundsBackend {
  /** El nombre con el que la persona la organizaría, o `null` si no la puede iniciar. */
  organizer(document: string | null): Promise<string | null>;
  create(
    document: string | null,
    guests: readonly string[],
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
  /** Olvida una recordada que organiza otra persona, con su enlace. */
  forget(id: string): Promise<void>;
  /** Escucha las recordadas cada vez que alguna cambia, con quién ha firmado en las que organiza la persona; devuelve con qué dejar de escuchar. */
  onChanged(
    listener: (rounds: readonly RememberedRound[], signed: readonly SomeoneSigned[]) => void,
  ): () => void;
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
    forget: async () => {},
    onChanged: () => () => {},
    ...overrides,
  };
}
