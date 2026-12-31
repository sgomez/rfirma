//! Los secretos de la firma conjunta en su fichero cifrado, con las rondas y la sesión de Google de verdad sobre una carpeta temporal y un llavero en memoria (grada B, ADR-0010, ADR-0014).

use std::path::PathBuf;
use std::sync::Arc;

use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::{KeyringEntry, KeyringError};
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::identity::ports::Keyring;
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::google::{GoogleClient, SessionState};
use rfirma_lib::rounds::domain::key::RoundLink;
use rfirma_lib::rounds::ports::DriveAccess as _;
use rfirma_lib::rounds::{GoogleSession, RoundsRoot};
use rfirma_lib::signing::adapters::memory::Memory;

use crate::support::fake_google::{
    client, FakeGoogle, Person, OWN_CLIENT_ID, OWN_CLIENT_SECRET, REFRESH_PREFIX,
};
use crate::support::google_session::sign_in;
use crate::support::round_machine::{a_round, open, Machine};
use crate::support::round_on_drive::round_memory::secrets_in;
use crate::support::round_on_drive::RoundOnDrive;

/// Un equipo con varias rondas, sesión de Google y cliente propio.
struct Computer {
    machine: Machine,
    google: FakeGoogle,
    invited: Vec<RoundOnDrive>,
}

/// rFirma abierto en ese equipo.
struct Running {
    session: GoogleSession,
    rounds: RoundsRoot,
}

impl Computer {
    fn brand_new() -> Self {
        Self {
            machine: Machine::new(),
            google: FakeGoogle::where_the_person(Person::Accepts),
            invited: (0..3).map(|_| a_round()).collect(),
        }
    }

    fn with_everything_saved() -> Self {
        let computer = Self::brand_new();
        computer.save_everything();
        computer
    }

    fn save_everything(&self) {
        let running = self.started();
        running
            .session
            .use_own_client(&own_client_file())
            .expect("se pone");
        assert_eq!(sign_in(&running.session), Ok(SessionState::SignedIn));
        for round in &self.invited {
            open(&self.machine.started(&round.drive), round);
        }
    }

    fn paths(&self) -> Paths {
        Paths::under(self.machine.home.path())
    }

    fn file(&self) -> PathBuf {
        self.paths().secrets_file()
    }

    fn sealed(&self) -> Vec<u8> {
        std::fs::read(self.file()).expect("se han guardado secretos")
    }

    /// Una sesión guardada con el cliente de rFirma, y otra iniciada al reabrir con el llavero negado.
    fn signed_in_again_with_the_keyring_denied() -> (Self, Running) {
        let computer = Self::brand_new();
        let saved = computer.started_with(client()).session;
        assert_eq!(sign_in(&saved), Ok(SessionState::SignedIn));
        let denied = Some(KeyringError::AccessDenied);
        computer.machine.keyring.fail_with(denied);
        let running = computer.started_with(client());
        assert_eq!(running.session.state(), SessionState::SignedOut);
        let again = sign_in(&running.session);
        assert_eq!(again, Ok(SessionState::SignedInUntilExit));
        (computer, running)
    }

    fn started(&self) -> Running {
        self.started_with(None)
    }

    fn started_with(&self, built_in: Option<GoogleClient>) -> Running {
        let secrets = secrets_in(self.machine.home.path(), &self.machine.keyring);
        let memory = Arc::new(Memory::at(&self.paths()));
        Running {
            session: GoogleSession::with(
                built_in,
                self.google.service(),
                secrets.clone(),
                memory.clone(),
            ),
            rounds: RoundsRoot {
                remembered: rfirma_lib::rounds::remembered_in(memory, secrets),
                ..self.machine.started(&self.invited[0].drive)
            },
        }
    }

    fn assert_everything_is_there(&self, running: &Running) {
        assert_eq!(running.session.state(), SessionState::SignedIn);
        for round in &self.invited {
            let link = running.link_of(round).expect("el enlace sigue ahí");
            assert_eq!(link.to_string(), round.link);
        }
    }

    fn assert_nothing_is_there(&self, running: &Running) {
        assert_eq!(running.session.state(), SessionState::NoClient);
        for round in &self.invited {
            assert_eq!(why_not(running.link_of(round)), Situation::LinkLost);
        }
    }
}

impl Running {
    fn link_of(&self, round: &RoundOnDrive) -> Result<RoundLink, RoundError> {
        self.rounds.remembered.link_of(&id_of(round))
    }
}

fn id_of(round: &RoundOnDrive) -> String {
    rfirma_lib::rounds::domain::pasted::link_in(&round.link)
        .expect("es un enlace")
        .fingerprint()
}

fn why_not(result: Result<RoundLink, RoundError>) -> Situation {
    result.expect_err("no se puede leer").situation()
}

fn own_client_file() -> Vec<u8> {
    serde_json::json!({ "installed": {
        "client_id": OWN_CLIENT_ID,
        "client_secret": OWN_CLIENT_SECRET,
    }})
    .to_string()
    .into_bytes()
}

#[test]
fn reopening_and_asking_for_everything_reads_the_keyring_only_once() {
    let computer = Computer::with_everything_saved();
    let before = computer.machine.keyring.times_read();
    let running = computer.started();

    computer.assert_everything_is_there(&running);

    assert_eq!(computer.machine.keyring.times_read(), before + 1);
}

#[test]
fn asking_from_several_threads_reads_the_keyring_only_once() {
    let computer = Computer::with_everything_saved();
    let before = computer.machine.keyring.times_read();
    let running = computer.started();

    std::thread::scope(|scope| {
        for round in &computer.invited {
            scope.spawn(|| running.link_of(round).expect("el enlace sigue ahí"));
            scope.spawn(|| assert_eq!(running.session.state(), SessionState::SignedIn));
        }
    });

    assert_eq!(computer.machine.keyring.times_read(), before + 1);
}

#[test]
fn without_saved_secrets_the_keyring_is_not_asked() {
    let computer = Computer::brand_new();
    let running = computer.started();

    computer.assert_nothing_is_there(&running);
    running.session.sign_out().expect("no había sesión");
    running
        .rounds
        .forget(&id_of(&computer.invited[0]))
        .expect("no estaba");

    assert_eq!(computer.machine.keyring.times_asked(), 0);
}

#[test]
fn a_keyring_that_does_not_answer_loses_nothing() {
    let computer = Computer::with_everything_saved();
    let keyring = &computer.machine.keyring;
    let (sealed, key) = (computer.sealed(), keyring.kept());
    for (error, situation) in [
        (KeyringError::AccessDenied, Situation::KeyringDenied),
        (KeyringError::KeyNotDelivered, Situation::KeyringClosed),
        (KeyringError::NoKeyring, Situation::KeyringClosed),
    ] {
        keyring.fail_with(Some(error));
        let running = computer.started();
        let round = &computer.invited[0];

        assert_eq!(why_not(running.link_of(round)), situation);
        open(&running.rounds, round);
        assert!(running.rounds.forget(&id_of(round)).is_err());
        assert!(running.session.access_token().is_err());

        assert!(computer.sealed() == sealed, "{error:?} cambia el fichero");
        assert_eq!(keyring.kept(), key, "{error:?} cambia la clave");
        keyring.fail_with(None);
        let access = running.session.access_token();
        assert!(access.is_ok(), "la persona lo pide y ahora lo permite");
        computer.assert_everything_is_there(&running);
    }
}

#[test]
fn signing_out_with_the_keyring_denied_asks_only_once() {
    let computer = Computer::with_everything_saved();
    let keyring = &computer.machine.keyring;
    keyring.fail_with(Some(KeyringError::AccessDenied));
    let running = computer.started();
    let before = keyring.times_asked();

    assert!(running.session.sign_out().is_err());

    assert_eq!(keyring.times_asked(), before + 1);
}

#[test]
fn a_session_the_denied_keyring_still_keeps_is_not_called_closed() {
    let (computer, running) = Computer::signed_in_again_with_the_keyring_denied();

    assert!(running.session.sign_out().is_err());

    computer.machine.keyring.fail_with(None);
    let reopened = computer.started_with(client()).session;
    assert_eq!(reopened.state(), SessionState::SignedIn);
    assert_eq!(running.session.sign_out(), Ok(SessionState::SignedOut));
    let reopened = computer.started_with(client()).session;
    assert_eq!(reopened.state(), SessionState::SignedOut);
}

#[test]
fn changing_the_own_client_with_the_keyring_denied_asks_only_once() {
    let put: fn(&GoogleSession) -> _ = |session| session.use_own_client(&own_client_file());
    let reopened_and_denied = || {
        let computer = Computer::with_everything_saved();
        let denied = Some(KeyringError::AccessDenied);
        computer.machine.keyring.fail_with(denied);
        let running = computer.started();
        (computer, running)
    };
    for ((computer, running), change) in [
        (reopened_and_denied(), put),
        (reopened_and_denied(), GoogleSession::forget_own_client),
        (Computer::signed_in_again_with_the_keyring_denied(), put),
    ] {
        let own = running.session.own_client_id();
        let before = computer.machine.keyring.times_asked();

        let refused = change(&running.session).expect_err("negado");

        assert_eq!(refused.situation(), Situation::KeyringDenied);
        assert_eq!(computer.machine.keyring.times_asked(), before + 1);
        assert_eq!(running.session.own_client_id(), own);
    }
}

#[test]
fn with_the_key_lost_rfirma_starts_over() {
    let computer = Computer::with_everything_saved();
    computer.machine.keyring.lose_everything();

    computer.assert_nothing_is_there(&computer.started());

    computer.save_everything();
    computer.assert_everything_is_there(&computer.started());
}

#[test]
fn with_the_file_damaged_rfirma_starts_over() {
    let computer = Computer::with_everything_saved();
    let sealed = computer.sealed();
    let cut = sealed[..sealed.len() - 1].to_vec();
    for damaged in [cut, b"cualquier cosa".to_vec(), Vec::new()] {
        std::fs::write(computer.file(), damaged).expect("se escribe");

        computer.assert_nothing_is_there(&computer.started());

        computer.save_everything();
        computer.assert_everything_is_there(&computer.started());
    }
}

#[test]
fn a_file_of_a_future_version_stays_as_it_was() {
    let computer = Computer::with_everything_saved();
    let mut future = b"rfirma-secrets 2\n".to_vec();
    future.extend(b"un formato que nadie conoce todavia");
    std::fs::write(computer.file(), &future).expect("se escribe");
    let asked = computer.machine.keyring.times_asked();
    let running = computer.started();
    let round = &computer.invited[0];

    assert_eq!(why_not(running.link_of(round)), Situation::KeyringClosed);
    open(&running.rounds, round);
    assert!(running.rounds.forget(&id_of(round)).is_err());
    running
        .session
        .use_own_client(&own_client_file())
        .expect("dura lo que dura rFirma");
    assert_eq!(
        sign_in(&running.session),
        Ok(SessionState::SignedInUntilExit)
    );

    assert!(computer.sealed() == future);
    assert_eq!(computer.machine.keyring.times_asked(), asked);
}

#[test]
fn what_is_erased_does_not_come_back() {
    let computer = Computer::with_everything_saved();
    let running = computer.started();
    let [gone, kept @ ..] = computer.invited.as_slice() else {
        panic!("hay rondas");
    };

    running.rounds.forget(&id_of(gone)).expect("se quita");
    running.session.sign_out().expect("se cierra");

    let reopened = computer.started();
    assert_eq!(reopened.session.state(), SessionState::SignedOut);
    assert_eq!(why_not(reopened.link_of(gone)), Situation::LinkLost);
    for round in kept {
        assert!(reopened.link_of(round).is_ok());
        reopened.rounds.forget(&id_of(round)).expect("se quita");
    }
    reopened.session.forget_own_client().expect("se quita");
    assert!(!computer.file().exists(), "no queda nada que guardar");
}

#[test]
fn what_is_erased_with_the_key_lost_does_not_come_back_with_it() {
    let computer = Computer::with_everything_saved();
    let copy = computer.machine.keyring.kept();
    computer.machine.keyring.lose_everything();

    computer
        .started()
        .rounds
        .forget(&id_of(&computer.invited[0]))
        .expect("se quita");
    computer.machine.keyring.put_back(copy);

    let link = computer.started().link_of(&computer.invited[0]);
    assert_eq!(why_not(link), Situation::LinkLost);
}

#[test]
fn nothing_on_disk_says_what_is_saved() {
    let computer = Computer::with_everything_saved();
    let mut private = vec![
        "rfirma://".to_owned(),
        "ronda-".to_owned(),
        "google-".to_owned(),
        OWN_CLIENT_SECRET.to_owned(),
        REFRESH_PREFIX.to_owned(),
    ];
    for round in &computer.invited {
        let (start, key) = round.link.split_once('#').expect("lleva clave");
        private.push(key.to_owned());
        private.extend(start.rsplit('/').next().map(str::to_owned));
    }
    private.extend(computer.machine.keyring.kept().into_values());

    let on_disk = computer.machine.everything_on_disk();

    assert!(on_disk.iter().any(|(path, _)| *path == computer.file()));
    for (path, content) in on_disk {
        for told in &private {
            assert!(!content.contains(told), "{} dice {told}", path.display());
        }
    }
}

#[test]
fn the_pin_of_the_installed_store_stays_in_its_own_entry() {
    let computer = Computer::brand_new();
    let factory = computer.machine.keyring.factory();
    let pin = ProtectedSecret::from_str("el pin que ya estaba");
    let desktop = factory().expect("hay llavero");
    let entry = KeyringEntry::named("almacen-pin");
    desktop.save(&entry, &pin).expect("se guarda");

    computer.save_everything();

    assert_eq!(desktop.pin(), Ok(pin));
    assert_eq!(
        computer.machine.keyring.kept().len(),
        2,
        "el PIN y la clave"
    );
}
