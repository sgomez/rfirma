//! El puerto de la sesión de Google de quien organiza una firma conjunta, con su doble en memoria. Sin React.

export type GoogleSession = "noClient" | "signedOut" | "signedIn" | "signedInUntilExit";

export interface GoogleAccount {
  read(): Promise<GoogleSession>;
  /** La dirección de la cuenta con la sesión iniciada; rechaza si no se puede saber. */
  email(): Promise<string>;
  /** Abre Google en el navegador y espera; si la persona no acepta, `signedOut`. Un inicio nuevo cancela el que esperaba. */
  signIn(): Promise<GoogleSession>;
  cancelSignIn(): Promise<void>;
  signOut(): Promise<GoogleSession>;
  /** El identificador del cliente propio, o `null` si no hay. */
  ownClient(): Promise<string | null>;
  /** Elige el fichero de un cliente propio y lo pone, cerrando la sesión; `null` si no se elige ninguno. */
  chooseOwnClient(): Promise<string | null>;
  /** Quita el cliente propio y cierra la sesión. */
  removeOwnClient(): Promise<GoogleSession>;
}

export const OWN_CLIENT = "000000000000-ejemplo.apps.googleusercontent.com";

/** Un doble con esa sesión y ese cliente propio, que se inicia y se cambia en cuanto se pide. */
export function inMemoryGoogleAccount(
  session: GoogleSession = "signedOut",
  overrides: Partial<GoogleAccount> = {},
  ownClient: string | null = null,
): GoogleAccount {
  const builtIn = session !== "noClient";
  let current = session;
  let own = ownClient;
  const signedOut = (): GoogleSession => (builtIn || own !== null ? "signedOut" : "noClient");
  return {
    read: async () => current,
    email: async () => "marta@example.com",
    signIn: async () => {
      if (current !== "noClient") current = "signedIn";
      return current;
    },
    cancelSignIn: async () => {},
    signOut: async () => {
      current = signedOut();
      return current;
    },
    ownClient: async () => own,
    chooseOwnClient: async () => {
      own = OWN_CLIENT;
      current = signedOut();
      return own;
    },
    removeOwnClient: async () => {
      own = null;
      current = signedOut();
      return current;
    },
    ...overrides,
  };
}
