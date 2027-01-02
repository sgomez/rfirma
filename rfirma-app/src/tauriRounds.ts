//! Los puertos de Tauri de la firma conjunta: crearla con su avance, abrir la de un enlace, firmar en ella, las recordadas, su consulta y cuándo cambian, abrir el correo y la cuenta de Google de quien organiza.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { GoogleAccount, GoogleSession } from "./rounds/googleAccount";
import type {
  CheckedRound,
  CompletedRound,
  CreatedRound,
  RememberedRound,
  RoundParticipant,
  RoundProgress,
  RoundSharing,
  RoundSigningResult,
  RoundSigningStep,
  RoundsBackend,
  SavedRound,
  SharedRound,
  SomeoneSigned,
} from "./rounds/round";

const ROUND_PROGRESS = "round-progress";
const ROUND_SIGNING_PROGRESS = "round-signing-progress";
const ROUNDS_CHANGED = "rounds-changed";
const ROUNDS_CHECKING = "rounds-checking";
const ROUNDS_CHECKED = "rounds-checked";

interface RoundNews {
  rounds: RememberedRound[];
  signed: SomeoneSigned[];
  completed: CompletedRound[];
}

export function tauriRounds(): RoundsBackend {
  let subscribed: Promise<unknown> = Promise.resolve();
  /** Escucha ese evento y devuelve con qué dejar de escuchar. */
  const hearing = <T>(event: string, listener: (payload: T) => void): (() => void) => {
    let listening = true;
    const stopping = listen<T>(event, ({ payload }) => {
      if (listening) listener(payload);
    });
    subscribed = Promise.allSettled([subscribed, stopping]);
    return () => {
      listening = false;
      void stopping.then((stop) => stop());
    };
  };

  return {
    organizer: (document) => invoke<RoundSharing | null>("round_organizer", { document }),
    create: async (document, guests, organizerSigns, onProgress) => {
      const stop = await listen<RoundProgress>(ROUND_PROGRESS, (event) =>
        onProgress(event.payload),
      );
      try {
        return await invoke<CreatedRound>("create_round", { document, guests, organizerSigns });
      } finally {
        stop();
      }
    },
    openMail: (subject, message) => invoke<void>("open_round_mail", { subject, message }),
    open: (text) => invoke<SharedRound>("open_round", { text }),
    list: () => invoke<RememberedRound[]>("list_rounds"),
    openAgain: (id) => invoke<SharedRound>("open_remembered_round", { id }),
    forget: (id) => invoke<void>("forget_round", { id }),
    shareAgain: (id) => invoke<CreatedRound>("share_round_again", { id }),
    stopSharing: (id) => invoke<void>("stop_sharing_round", { id }),
    save: (id) => invoke<SavedRound | null>("save_round_document", { id }),
    lookAgain: (id) => invoke<SharedRound>("look_at_round", { id }),
    participant: (id, certificate, chosen) =>
      invoke<RoundParticipant>("round_participant", { id, certificate, chosen }),
    sign: async (order, signer, onStep) => {
      const stop = await listen<{ id: string; step: RoundSigningStep }>(
        ROUND_SIGNING_PROGRESS,
        ({ payload }) => {
          if (payload.id === order.document) onStep(payload.step);
        },
      );
      try {
        return await invoke<RoundSigningResult>("sign_round", { order, chosen: signer });
      } finally {
        stop();
      }
    },
    cancelSigning: (id) => invoke<void>("cancel_round_signing", { id }),
    checkSignature: (id) => invoke<RoundSigningResult>("check_round_signature", { id }),
    onChanged: (listener) =>
      hearing<RoundNews>(ROUNDS_CHANGED, ({ rounds, signed, completed }) =>
        listener(rounds, signed, completed),
      ),
    check: async () => {
      await subscribed;
      return invoke<CheckedRound[]>("check_rounds");
    },
    onChecking: (listener) => hearing<null>(ROUNDS_CHECKING, () => listener()),
    onChecked: (listener) => hearing<CheckedRound[]>(ROUNDS_CHECKED, listener),
  };
}

export function tauriGoogleAccount(): GoogleAccount {
  return {
    read: () => invoke<GoogleSession>("read_google_session"),
    email: () => invoke<string>("read_google_account_email"),
    signIn: () => invoke<GoogleSession>("sign_in_to_google"),
    cancelSignIn: () => invoke<void>("cancel_google_sign_in"),
    signOut: () => invoke<GoogleSession>("sign_out_of_google"),
    ownClient: () => invoke<string | null>("read_own_google_client"),
    chooseOwnClient: () => invoke<string | null>("choose_own_google_client"),
    removeOwnClient: () => invoke<GoogleSession>("remove_own_google_client"),
  };
}
