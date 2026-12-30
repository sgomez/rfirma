//! El puerto de la barra de título nativa: el estado que la ventana le manda y las acciones que devuelve, con su doble en memoria y la barra ausente. Sin React.

export type TitlebarActionName =
  | "open"
  | "status"
  | "preferences"
  | "feedback"
  | "about"
  | "clearRecents"
  | "massSigningFolder";

/** Lo que devuelve la barra: el control pulsado y, en una fila, su identificador. */
export type TitlebarAction =
  | { action: TitlebarActionName | "openLink" }
  | { action: "recent"; path: string }
  | { action: "openRound" | "removeRound"; id: string };

/** Las etiquetas de la barra, ya traducidas por la ventana. */
interface TitlebarLabels {
  open: string;
  openTooltip: string;
  warning: string;
  menu: string;
  status: string;
  preferences: string;
  feedback: string;
  about: string;
  recents: string;
  clearRecents: string;
  notFound: string;
  openMenu: string;
  massSigning: string;
  massSigningFolder: string;
}

/** Lo que pinta cada entrada de «Abiertos recientemente»; `path` es el identificador del reciente. */
export interface TitlebarRecent {
  path: string;
  name: string;
  location: string | null;
  signed: boolean;
  found: boolean;
}

/** Una firma conjunta de la barra, con lo que pinta su fila. */
export interface TitlebarRound {
  id: string;
  name: string;
  status: string;
  awaitsYou: boolean;
  news: boolean;
  dimmed: boolean;
  removable: boolean;
}

/** Las entradas «PDF…», «Carpeta…» y «Enlace…» del botón de abrir y las firmas conjuntas que las siguen. */
interface TitlebarOpenEntries {
  pdf: string;
  folder: string;
  link: string;
  roundsHeading: string;
  removeRound: string;
  roundNews: string;
  rounds: readonly TitlebarRound[];
}

interface TitlebarState {
  openVisible: boolean;
  warningVisible: boolean;
  labels: TitlebarLabels;
  recents: readonly TitlebarRecent[];
  openEntries?: TitlebarOpenEntries;
}

export interface NativeTitlebar {
  show(state: TitlebarState): void;
  /** Devuelve con qué dejar de escuchar. */
  onAction(listener: (action: TitlebarAction) => void): () => void;
}

export interface InMemoryNativeTitlebar extends NativeTitlebar {
  readonly shown: readonly TitlebarState[];
  readonly latest: TitlebarState | null;
  press(action: TitlebarAction): void;
}

export function inMemoryNativeTitlebar(): InMemoryNativeTitlebar {
  const shown: TitlebarState[] = [];
  const listeners = new Set<(action: TitlebarAction) => void>();
  return {
    get shown() {
      return shown;
    },
    get latest() {
      return shown.at(-1) ?? null;
    },
    show: (state) => {
      shown.push(state);
    },
    onAction: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    press: (action) => {
      for (const listener of [...listeners]) listener(action);
    },
  };
}

/** La barra de las plataformas que no la tienen: no enseña nada y no emite nada. */
export function absentNativeTitlebar(): NativeTitlebar {
  return {
    show: () => {},
    onAction: () => () => {},
  };
}
