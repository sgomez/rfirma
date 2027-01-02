//! Consultar las rondas recordadas: cada cuánto, cómo ha ido con cada una y sin que haya dos consultas a la vez, con el adaptador HTTP de verdad contra un Drive falso (grada B, ADR-0014).

use crate::support::fake_drive;
use crate::support::round_machine;
use crate::support::round_on_drive;
use crate::support::versions_by_hand;
use std::cell::Cell;
use std::sync::Mutex;

use fake_drive::GOOGLE_DATE;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::application::following::{CheckMoment, CheckOutcome, RoundsCheck};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::keep_checking;
use rfirma_lib::rounds::ports::VersionReader;
use rfirma_lib::signing::domain::DocumentSignatures;
use round_machine::{
    a_round, check, nobody_answers, only_one, open, organized_on, signs, the_original, who_signed,
    Machine, ANA, LUIS, ORGANIZER,
};
use round_on_drive::GUESTS;
use versions_by_hand::{signed_over, ByHand};

fn outcomes(check: &RoundsCheck) -> Vec<(String, CheckOutcome)> {
    let rounds = check.rounds.iter();
    rounds
        .map(|round| (round.id.clone(), round.outcome))
        .collect()
}

#[test]
fn a_round_that_has_not_changed_is_checked_without_downloading_the_document_again() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    check(&rounds);
    let original = round.invitation().original;
    let downloads = || {
        let asked = round.drive.received();
        asked
            .iter()
            .filter(|asked| asked.path.contains(&original))
            .count()
    };
    let before = downloads();

    check(&rounds);
    assert_eq!(downloads(), before);

    round.reserve(0, LUIS, &the_original(), 5);
    check(&rounds);
    round.drive.set_the_clock(GOOGLE_DATE + 3_600);
    check(&rounds);
    let late = signed_over(&the_original(), "2026-03-10T09", GUESTS[1]);
    round.upload(0, &late);

    assert_eq!(who_signed(check(&rounds)), [GUESTS[1]]);
}

#[test]
fn whoever_denies_the_keyring_is_not_asked_again_by_the_periodic_check() {
    let machine = Machine::new();
    let round = a_round();
    open(&machine.started(&round.drive), &round);
    let rounds = machine.started(&round.drive);
    machine.keyring.fail_with(Some(KeyringError::AccessDenied));
    let before = machine.keyring.times_asked();

    check(&rounds);
    check(&rounds);

    assert_eq!(machine.keyring.times_asked(), before + 1);
    machine.keyring.fail_with(None);
    let id = only_one(&rounds).id;
    assert!(rounds.open_again(&id, &ByHand).is_ok());
}

#[test]
fn it_waits_before_the_first_check_and_checks_after_each_wait() {
    let round = a_round();
    let machine = Machine::new();
    let rounds = machine.started(&round.drive);
    open(&rounds, &round);
    let first = signs(&round, 0, LUIS, &the_original());
    let waits = Cell::new(0);
    let seen = Mutex::new(Vec::new());

    keep_checking(
        || {
            if let Some(news) = check(&rounds) {
                let missing = news.rounds[0].missing();
                seen.lock().expect("vale").push((waits.get(), missing));
            }
        },
        || {
            waits.set(waits.get() + 1);
            if waits.get() == 2 {
                signs(&round, 1, ANA, &first);
            }
            waits.get() < 4
        },
    );

    assert_eq!(seen.into_inner().expect("vale"), [(1, 1), (2, 0)]);
    assert_eq!(waits.get(), 4);
}

#[test]
fn each_check_tells_when_it_starts_and_when_it_ends_even_with_nothing_new() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let told = Mutex::new(Vec::new());

    rounds.check(&ByHand, &|moment| {
        told.lock().expect("vale").push(match moment {
            CheckMoment::Started => None,
            CheckMoment::Finished(check) => Some((check.news.is_some(), outcomes(check))),
        });
    });

    let id = only_one(&rounds).id;
    let nothing_new = (false, vec![(id, CheckOutcome::Checked)]);
    assert_eq!(told.into_inner().expect("vale"), [None, Some(nothing_new)]);
}

#[test]
fn without_connection_each_round_says_so() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let mut rounds = machine.started(&round.drive);
    rounds.drive = nobody_answers();

    let checked = rounds.check(&ByHand, &|_| {});

    let id = only_one(&rounds).id;
    assert_eq!(outcomes(&checked), [(id, CheckOutcome::Offline)]);
}

/// Un juez que no puede con los documentos que lleven esa línea.
struct StumblesOn(&'static str);

impl VersionReader for StumblesOn {
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError> {
        if String::from_utf8_lossy(version).contains(self.0) {
            return Err(RoundError::new(Situation::Unexpected, "no se entiende"));
        }
        ByHand.signatures(version)
    }

    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError> {
        ByHand.extends(previous, next)
    }
}

#[test]
fn a_round_that_fails_does_not_stop_the_others_from_being_checked() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let sound = only_one(&rounds).id;
    let guests = GUESTS.map(str::to_owned);
    let pdf = signed_over(b"%PDF-1.7 el roto\n", "2026-03-10T08", ORGANIZER);
    let another = NewRound::of(&pdf, "Roto.pdf", Some(ORGANIZER), &guests).expect("cabe");
    let another = rounds.create(&another, &|_| {}).expect("la ronda se crea");
    signs(&round, 0, LUIS, &the_original());

    let checked = rounds.check(&StumblesOn("el roto"), &|_| {});

    assert_eq!(
        outcomes(&checked),
        [
            (another.link.fingerprint(), CheckOutcome::Failed),
            (sound, CheckOutcome::Checked),
        ]
    );
    assert_eq!(who_signed(checked.news.clone()), [GUESTS[1]]);
}

#[test]
fn whoever_denies_the_keyring_is_told_that_it_could_not_be_checked() {
    let machine = Machine::new();
    let round = a_round();
    open(&machine.started(&round.drive), &round);
    let rounds = machine.started(&round.drive);
    machine.keyring.fail_with(Some(KeyringError::AccessDenied));

    let checked = rounds.check(&ByHand, &|_| {});

    let id = only_one(&rounds).id;
    assert_eq!(outcomes(&checked), [(id, CheckOutcome::Failed)]);
}

#[test]
fn a_remembered_round_opened_with_its_message_is_checked_without_the_keyring() {
    let machine = Machine::new();
    let round = a_round();
    open(&machine.started(&round.drive), &round);
    let rounds = machine.started(&round.drive);
    machine.keyring.fail_with(Some(KeyringError::AccessDenied));
    let id = open(&rounds, &round);
    let before = machine.keyring.times_asked();

    let checked = rounds.check(&ByHand, &|_| {});

    assert_eq!(outcomes(&checked), [(id, CheckOutcome::Checked)]);
    assert_eq!(machine.keyring.times_asked(), before);
}

#[test]
fn a_round_of_a_newer_format_keeps_its_state_and_link_and_the_others_are_checked() {
    let machine = Machine::new();
    let newer = a_round();
    let rounds = machine.started(&newer.drive);
    let id = open(&rounds, &newer);
    let before = only_one(&rounds);
    let mut invitation = newer.invitation();
    invitation.version += 1;
    newer.replace_the_invitation(&serde_json::to_vec(&invitation).expect("se escribe"));
    let rounds = machine.started(&newer.drive);
    let guests = GUESTS.map(str::to_owned);
    let pdf = signed_over(b"%PDF-1.7 el otro\n", "2026-03-10T08", ORGANIZER);
    let another = NewRound::of(&pdf, "Otro.pdf", Some(ORGANIZER), &guests).expect("cabe");
    let another = rounds.create(&another, &|_| {}).expect("la ronda se crea");

    let checked = rounds.check(&ByHand, &|_| {});
    let failed = rounds.open_again(&id, &ByHand).err().expect("no se abre");

    assert_eq!(
        outcomes(&checked),
        [
            (another.link.fingerprint(), CheckOutcome::Checked),
            (id.clone(), CheckOutcome::Failed),
        ]
    );
    assert_eq!(failed.situation(), Situation::NewerAppNeeded);
    let after = rounds.remembered.list();
    let after = after.iter().find(|round| round.id == id);
    assert!(after == Some(&before));
    assert!(rounds.remembered.link_of(&id).is_ok());
}
