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
  status: "awaitsYou" | "awaitsOthers" | "signedByAll" | "expired" | "noLongerShared";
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
  /** Escucha las recordadas cada vez que alguna cambia; devuelve con qué dejar de escuchar. */
  onChanged(listener: (rounds: readonly RememberedRound[]) => void): () => void;
}

/** Un doble que no ofrece ninguna mientras no se diga otra cosa. */
export function inMemoryRounds(overrides: Partial<RoundsBackend> = {}): RoundsBackend {
  return {
    organizer: async () => null,
    create: () => Promise.reject(new Error("no hay quien cree firmas conjuntas")),
    openMail: async () => {},
    open: () => Promise.reject(new Error("no hay quien abra firmas conjuntas")),
    onChanged: () => () => {},
    ...overrides,
  };
}
