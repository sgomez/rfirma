//! El puerto del cierre de la ventana principal: quien puede vetar la petición de cerrar y quien cierra de verdad, con su doble en memoria. Sin React.

/** Lo que la ventana puede hacer con su propio cierre. */
export interface WindowClosing {
  /** Escucha la petición de cerrar; si el oyente devuelve `true`, la ventana no se cierra. Devuelve con qué dejar de escuchar. */
  onRequested(veto: () => boolean): () => void;
  /** Cierra la ventana sin volver a preguntar. */
  close(): void;
}

/** El doble en memoria: una prueba pide cerrar con `request` y ve si se vetó y cuántas veces se cerró. */
export interface InMemoryWindowClosing extends WindowClosing {
  /** Pide cerrar la ventana; devuelve si algún oyente lo vetó. */
  request(): boolean;
  readonly closed: number;
}

export function inMemoryWindowClosing(): InMemoryWindowClosing {
  const listeners = new Set<() => boolean>();
  let closed = 0;
  return {
    onRequested: (veto) => {
      listeners.add(veto);
      return () => listeners.delete(veto);
    },
    close: () => {
      closed += 1;
    },
    request: () => [...listeners].map((veto) => veto()).some(Boolean),
    get closed() {
      return closed;
    },
  };
}
