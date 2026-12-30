//! La sesión de Google y el cliente propio tal como los enseña y los cambia Preferencias.

import { useCallback, useEffect, useRef, useState } from "react";
import { classify, type NamedFailure } from "../errors/classify";
import type { GoogleAccount, GoogleSession } from "../rounds/googleAccount";

export type ClientChange = "choose" | "remove";

const REJECTIONS = ["googleClientNotDesktop", "googleClientFileInvalid"];

const isSignedIn = (session: GoogleSession | null) =>
  session === "signedIn" || session === "signedInUntilExit";

export function useGoogleSettings(google: GoogleAccount) {
  const [session, setSession] = useState<GoogleSession | null>(null);
  const [email, setEmail] = useState<string | null>(null);
  const [client, setClient] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [failure, setFailure] = useState<NamedFailure | null>(null);
  const [rejection, setRejection] = useState<string | null>(null);
  const [opened, setOpened] = useState<boolean | null>(null);
  const turns = useRef(0);
  const pending = useRef(false);

  const refresh = useCallback(async () => {
    const [read, own] = await Promise.all([google.read(), google.ownClient()]);
    setSession(read);
    setClient(own);
    if (!isSignedIn(read)) return setEmail(null);
    try {
      setEmail(await google.email());
    } catch {
      setEmail(null);
      // Si Google ha rechazado la sesión, preguntar por la cuenta la ha cerrado.
      setSession(await google.read());
    }
  }, [google]);

  const attempt = async (action: () => Promise<unknown>) => {
    setFailure(null);
    setRejection(null);
    try {
      await action();
      await refresh();
    } catch (thrown) {
      const failed = classify(thrown);
      if (REJECTIONS.includes(failed.situation)) setRejection(failed.situation);
      else setFailure(failed);
    }
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: `attempt` cambia en cada pintada.
  useEffect(() => {
    void attempt(async () => {});
  }, [refresh]);

  const stopWaiting = useCallback(() => {
    if (!pending.current) return;
    pending.current = false;
    turns.current += 1;
    void google.cancelSignIn().catch(() => {});
  }, [google]);

  useEffect(() => stopWaiting, [stopWaiting]);

  const usable = session !== "noClient" || client !== null;
  const unfolded = opened ?? (client !== null || session === "noClient" || rejection !== null);

  return {
    session,
    signedIn: isSignedIn(session),
    email,
    client,
    usable,
    waiting,
    failure,
    rejection,
    unfolded,
    toggle: () => setOpened(!unfolded),
    signIn: async () => {
      turns.current += 1;
      const turn = turns.current;
      pending.current = true;
      setWaiting(true);
      await attempt(() => google.signIn());
      if (turn !== turns.current) return;
      pending.current = false;
      setWaiting(false);
    },
    cancelSignIn: () => {
      stopWaiting();
      setWaiting(false);
    },
    signOut: () => attempt(() => google.signOut()),
    changeClient: (change: ClientChange) => {
      setOpened(true);
      return attempt(() =>
        change === "choose" ? google.chooseOwnClient() : google.removeOwnClient(),
      );
    },
  };
}
