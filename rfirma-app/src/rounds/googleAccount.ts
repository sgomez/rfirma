//! El puerto de la sesión de Google de quien organiza una firma conjunta, con su doble en memoria. Sin React.

export type GoogleSession = "noClient" | "signedOut" | "signedIn" | "signedInUntilExit";

export interface GoogleAccount {
  read(): Promise<GoogleSession>;
  /** Abre Google en el navegador y espera; si la persona no acepta, `signedOut`. Un inicio nuevo cancela el que esperaba. */
  signIn(): Promise<GoogleSession>;
  cancelSignIn(): Promise<void>;
  signOut(): Promise<GoogleSession>;
}

/** Un doble con esa sesión, que se inicia en cuanto se pide. */
export function inMemoryGoogleAccount(
  session: GoogleSession = "signedOut",
  overrides: Partial<GoogleAccount> = {},
): GoogleAccount {
  let current = session;
  return {
    read: async () => current,
    signIn: async () => {
      if (current !== "noClient") current = "signedIn";
      return current;
    },
    cancelSignIn: async () => {},
    signOut: async () => {
      if (current !== "noClient") current = "signedOut";
      return current;
    },
    ...overrides,
  };
}
