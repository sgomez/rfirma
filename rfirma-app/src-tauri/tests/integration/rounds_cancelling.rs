//! Dejar de compartir una ronda, con el adaptador HTTP de verdad contra un Drive falso, la memoria de verdad en una carpeta temporal y un llavero en memoria (grada B, ADR-0014).

use crate::support::fake_drive;
use crate::support::round_on_drive;
use crate::support::versions_by_hand;
use fake_drive::{Behaviour, FakeDrive, GOOGLE_DATE};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::remembered::RoundStatus;
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::RoundsRoot;
use round_on_drive::round_memory::{remembered_in, FakeKeyring};
use round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use tempfile::TempDir;
use versions_by_hand::{signed_over, ByHand};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const EIGHT_DAYS: u64 = 8 * 24 * 60 * 60;

struct Machine {
    home: TempDir,
    keyring: FakeKeyring,
}

impl Machine {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().expect("hay directorio temporal"),
            keyring: FakeKeyring::default(),
        }
    }

    fn started(&self, drive: &FakeDrive) -> RoundsRoot {
        RoundsRoot {
            remembered: remembered_in(self.home.path(), &self.keyring),
            ..rounds_on(drive)
        }
    }
}

fn a_round_on(behaviour: Behaviour, machine: &Machine) -> (RoundOnDrive, String) {
    let drive = FakeDrive::that(behaviour);
    let guests = GUESTS.map(str::to_owned);
    let pdf = signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER);
    let round = NewRound::of(&pdf, DOCUMENT, Some(ORGANIZER), &guests).expect("cabe");
    let created = machine
        .started(&drive)
        .create(&round, &|_| {})
        .expect("la ronda se crea");
    let link = created.link.to_string();
    let id = created.link.fingerprint();
    (RoundOnDrive { drive, link }, id)
}

fn a_round(machine: &Machine) -> (RoundOnDrive, String) {
    a_round_on(Behaviour::Ordinary, machine)
}

fn situation_of<T>(result: Result<T, RoundError>) -> Situation {
    match result {
        Ok(_) => panic!("tenia que fallar"),
        Err(error) => error.situation(),
    }
}

fn assert_forgotten(machine: &Machine, rounds: &RoundsRoot, id: &str) {
    assert!(rounds.remembered.list().is_empty());
    let reopened = remembered_in(machine.home.path(), &machine.keyring);
    assert_eq!(situation_of(reopened.link_of(id)), Situation::LinkLost);
}

#[test]
fn after_cancelling_nothing_is_read_and_the_round_leaves_the_list_and_the_keyring() {
    let machine = Machine::new();
    let (round, id) = a_round(&machine);
    let rounds = machine.started(&round.drive);

    rounds.stop_sharing(&id).expect("se cancela");

    assert!(round.drive.stored().is_empty());
    assert_eq!(
        situation_of(rounds.open(&round.link, &ByHand)),
        Situation::LinkGone
    );
    assert_forgotten(&machine, &rounds, &id);
}

#[test]
fn a_round_that_has_expired_is_cancelled_too() {
    let machine = Machine::new();
    let (round, id) = a_round(&machine);
    round.drive.set_the_clock(GOOGLE_DATE + EIGHT_DAYS);
    let rounds = machine.started(&round.drive);

    rounds.stop_sharing(&id).expect("se cancela");

    assert!(round.drive.stored().is_empty());
    assert_forgotten(&machine, &rounds, &id);
}

#[test]
fn another_machine_of_the_organizer_cancels_it_and_closes_it() {
    let (first, second) = (Machine::new(), Machine::new());
    let (round, id) = a_round(&first);
    let rounds = second.started(&round.drive);
    rounds.open(&round.link, &ByHand).expect("se abre");

    rounds.stop_sharing(&id).expect("se cancela");

    assert!(round.drive.stored().is_empty());
    assert_forgotten(&second, &rounds, &id);
    assert!(rounds.opened.get(&id).is_err());
}

#[test]
fn without_a_keyring_the_open_round_is_cancelled_too() {
    let machine = Machine {
        keyring: FakeKeyring::absent(),
        ..Machine::new()
    };
    let (round, id) = a_round(&machine);
    let rounds = machine.started(&round.drive);
    rounds.open(&round.link, &ByHand).expect("se abre");

    rounds.stop_sharing(&id).expect("se cancela");

    assert!(round.drive.stored().is_empty());
}

#[test]
fn a_folder_out_of_reach_of_this_session_is_told_apart_and_the_round_stays_in_the_list() {
    let machine = Machine::new();
    let (round, id) = a_round(&machine);
    round.drive.belongs_to_another_account();
    let rounds = machine.started(&round.drive);

    let refused = rounds.stop_sharing(&id);

    assert_eq!(situation_of(refused), Situation::FolderOutOfReach);
    assert_eq!(rounds.remembered.list().len(), 1);
    let reopened = remembered_in(machine.home.path(), &machine.keyring);
    assert!(reopened.link_of(&id).is_ok());
}

#[test]
fn a_folder_that_cannot_be_deleted_is_told_and_the_round_stays_in_the_list() {
    let machine = Machine::new();
    let (round, id) = a_round_on(Behaviour::BreaksForGoodAfter(usize::MAX), &machine);
    let rounds = machine.started(&round.drive);

    let failed = rounds.stop_sharing(&id);

    assert_eq!(situation_of(failed), Situation::Unreachable);
    assert_eq!(rounds.remembered.list().len(), 1);
    let reopened = remembered_in(machine.home.path(), &machine.keyring);
    assert!(reopened.link_of(&id).is_ok());
}

#[test]
fn a_folder_that_drive_refuses_to_delete_is_told_as_refused_and_the_round_stays_in_the_list() {
    let machine = Machine::new();
    let (round, id) = a_round_on(Behaviour::ForbidsDeleting, &machine);
    let rounds = machine.started(&round.drive);

    let refused = rounds.stop_sharing(&id);

    assert_eq!(situation_of(refused), Situation::Refused);
    assert_eq!(rounds.remembered.list().len(), 1);
    let reopened = remembered_in(machine.home.path(), &machine.keyring);
    assert!(reopened.link_of(&id).is_ok());
}

#[test]
fn a_folder_out_of_reach_whose_link_is_refused_does_not_count_as_cancelled() {
    let machine = Machine::new();
    let (round, id) = a_round(&machine);
    round.drive.belongs_to_another_account();
    round.drive.refuses_the_link();
    let rounds = machine.started(&round.drive);

    let refused = rounds.stop_sharing(&id);

    assert_eq!(situation_of(refused), Situation::FolderOutOfReach);
    assert!(!round.drive.stored().is_empty());
    let reopened = remembered_in(machine.home.path(), &machine.keyring);
    assert!(reopened.link_of(&id).is_ok());
}

#[test]
fn a_folder_that_no_longer_exists_counts_as_cancelled() {
    let machine = Machine::new();
    let (round, id) = a_round(&machine);
    round.drive.delete_everything();
    let rounds = machine.started(&round.drive);

    rounds.stop_sharing(&id).expect("ya estaba cancelada");

    assert_forgotten(&machine, &rounds, &id);
}

#[test]
fn the_others_see_it_as_no_longer_shared() {
    let (organizer, guest) = (Machine::new(), Machine::new());
    let (round, id) = a_round(&organizer);
    let theirs = guest.started(&round.drive);
    theirs.open(&round.link, &ByHand).expect("se abre");

    organizer
        .started(&round.drive)
        .stop_sharing(&id)
        .expect("se cancela");
    theirs.check(&ByHand, &|_| {});

    let listed = theirs.remembered.list();
    assert_eq!(listed[0].status(), RoundStatus::NoLongerShared);
}
