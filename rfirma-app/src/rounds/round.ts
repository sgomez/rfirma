//! La firma conjunta en el lado de la interfaz: lo que se crea, su avance y el puerto `RoundsBackend`, con su doble en memoria. Sin React.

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

/** Quien organiza y nueve más. */
export const MAX_GUESTS = 9;

/** Quien crea las firmas conjuntas. En `document`, `null` es el que se acaba de firmar. */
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
}

/** Un doble que no ofrece ninguna mientras no se diga otra cosa. */
export function inMemoryRounds(overrides: Partial<RoundsBackend> = {}): RoundsBackend {
  return {
    organizer: async () => null,
    create: () => Promise.reject(new Error("no hay quien cree firmas conjuntas")),
    openMail: async () => {},
    ...overrides,
  };
}
