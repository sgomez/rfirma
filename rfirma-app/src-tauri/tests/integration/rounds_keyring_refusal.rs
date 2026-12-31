//! La negativa al llavero es una sola para la sesión de Google, el cliente propio y los enlaces de las rondas (grada B, ADR-0014).

use std::sync::Arc;

use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::{KeyringEntry, KeyringError};
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::rounds::domain::error::Situation;
use rfirma_lib::rounds::domain::google::SessionState;
use rfirma_lib::rounds::ports::{DriveAccess, OwnClientMemory};
use rfirma_lib::rounds::{of_this_desktop, GoogleSession, RoundsRoot};
use rfirma_lib::signing::adapters::memory::Memory;

use crate::support::round_machine::{a_round, check, only_one, open, Machine};
use crate::support::round_on_drive::round_memory::secrets_in;
use crate::support::round_on_drive::RoundOnDrive;
use crate::support::versions_by_hand::ByHand;

/// Un equipo con cliente propio y una ronda recordada, recién reabierto y con el llavero negado.
struct Denied {
    machine: Machine,
    round: RoundOnDrive,
    google: Arc<GoogleSession>,
    rounds: RoundsRoot,
    id: String,
}

impl Denied {
    fn new() -> Self {
        let machine = Machine::new();
        let round = a_round();
        open(&machine.started(&round.drive), &round);
        let memory = Arc::new(Memory::at(&Paths::under(machine.home.path())));
        memory
            .remember_own_client_id(Some("propio.apps.googleusercontent.com"))
            .expect("se apunta");
        let sealed = || secrets_in(machine.home.path(), &machine.keyring);
        let secrets = sealed()().expect("hay llavero");
        secrets
            .save(
                &KeyringEntry::named("google-client-secret"),
                &ProtectedSecret::from_str("secreto"),
            )
            .expect("se guarda");
        let (google, mut rounds) = of_this_desktop(memory, sealed());
        rounds.drive = round.drive.service();
        let id = only_one(&rounds).id;
        machine.keyring.fail_with(Some(KeyringError::AccessDenied));
        Self {
            machine,
            round,
            google,
            rounds,
            id,
        }
    }

    /// Cuántas veces acude al llavero lo que se haga.
    fn asked_by(&self, action: impl FnOnce(&Self)) -> usize {
        let before = self.machine.keyring.times_asked();
        action(self);
        self.machine.keyring.times_asked() - before
    }

    fn allow(&self) {
        self.machine.keyring.fail_with(None);
    }

    fn automatic_reads(&self) {
        self.google.state();
        check(&self.rounds);
    }
}

#[test]
fn denying_a_link_is_denying_the_session_and_the_own_client_too() {
    let desk = Denied::new();
    assert!(desk.rounds.remembered.link_of(&desk.id).is_err());

    assert_eq!(desk.asked_by(Denied::automatic_reads), 0);
}

#[test]
fn denying_the_secret_of_the_own_client_keeps_the_periodic_check_quiet() {
    let desk = Denied::new();
    assert_eq!(
        desk.asked_by(|desk| {
            desk.google.state();
        }),
        1
    );

    assert_eq!(desk.asked_by(Denied::automatic_reads), 0);
}

#[test]
fn denying_the_session_keeps_the_periodic_check_quiet() {
    let desk = Denied::new();
    let _ = desk.google.sign_out();

    assert_eq!(desk.asked_by(Denied::automatic_reads), 0);
}

#[test]
fn what_the_person_does_asks_again_and_once_allowed_the_automatic_reads_return() {
    let desk = Denied::new();
    desk.automatic_reads();
    assert_eq!(desk.google.state(), SessionState::NoClient);

    let asked = desk.asked_by(|desk| {
        let refused = desk.google.access_token().expect_err("negado");
        assert_eq!(refused.situation(), Situation::KeyringDenied);
    });
    assert_eq!(asked, 1);
    desk.allow();
    assert!(desk.rounds.open_again(&desk.id, &ByHand).is_ok());

    assert_eq!(desk.google.state(), SessionState::SignedOut);
}

#[test]
fn reading_a_secret_that_is_not_there_does_not_say_the_person_has_allowed_it() {
    let desk = Denied::new();
    desk.automatic_reads();
    desk.allow();

    assert!(desk.rounds.remembered.link_of("otra").is_err());

    assert_eq!(desk.asked_by(Denied::automatic_reads), 0);
}

#[test]
fn a_link_the_keyring_lets_save_brings_the_automatic_reads_back() {
    let desk = Denied::new();
    desk.automatic_reads();
    assert_eq!(desk.google.state(), SessionState::NoClient);
    desk.allow();

    open(&desk.rounds, &desk.round);

    assert_eq!(desk.google.state(), SessionState::SignedOut);
}

#[test]
fn a_link_the_keyring_denies_to_save_is_a_denial_too() {
    let desk = Denied::new();

    open(&desk.rounds, &desk.round);

    assert_eq!(desk.asked_by(Denied::automatic_reads), 0);
}
