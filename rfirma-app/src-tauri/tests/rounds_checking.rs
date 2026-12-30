//! Consultar las rondas recordadas: cada cuánto, cómo ha ido con cada una y sin que haya dos consultas a la vez, con el adaptador HTTP de verdad contra un Drive falso (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/round_machine.rs"]
mod round_machine;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;
#[path = "support/versions_by_hand.rs"]
mod versions_by_hand;

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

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
fn it_is_checked_on_starting_and_after_each_wait() {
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

    assert_eq!(seen.into_inner().expect("vale"), [(0, 1), (2, 0)]);
    assert_eq!(waits.get(), 4);
}

/// Un juez que avisa de que la consulta ha llegado a él y la para hasta que se le diga.
struct HeldUp {
    arrived: mpsc::SyncSender<()>,
    go_on: Mutex<mpsc::Receiver<()>>,
    has_waited: AtomicUsize,
}

impl VersionReader for HeldUp {
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError> {
        if self.has_waited.fetch_add(1, Ordering::SeqCst) == 0 {
            self.arrived.send(()).expect("se espera");
            let go_on = self.go_on.lock().expect("vale");
            go_on.recv().expect("se le dice");
        }
        ByHand.signatures(version)
    }

    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError> {
        ByHand.extends(previous, next)
    }
}

#[test]
fn two_checks_at_once_read_once_and_give_the_same_result() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    signs(&round, 0, LUIS, &the_original());
    let original = round.invitation().original;
    let (arrived, arrives) = mpsc::sync_channel(1);
    let (go, go_on) = mpsc::channel();
    let held_up = HeldUp {
        arrived,
        go_on: Mutex::new(go_on),
        has_waited: AtomicUsize::new(0),
    };
    let told = AtomicUsize::new(0);
    let tell = |moment: CheckMoment<'_>| {
        if matches!(moment, CheckMoment::Finished(_)) {
            told.fetch_add(1, Ordering::SeqCst);
        }
    };

    let (first, second) = std::thread::scope(|threads| {
        let first = threads.spawn(|| rounds.check(&held_up, &tell));
        arrives.recv().expect("llega al juez");
        let second = threads.spawn(|| rounds.check(&ByHand, &tell));
        std::thread::sleep(Duration::from_millis(50));
        go.send(()).expect("sigue esperando");
        (first.join().expect("acaba"), second.join().expect("acaba"))
    });

    assert_eq!(who_signed(first.news.clone()), [GUESTS[1]]);
    assert_eq!(who_signed(second.news.clone()), [GUESTS[1]]);
    assert_eq!(outcomes(&first), outcomes(&second));
    assert_eq!(told.load(Ordering::SeqCst), 1);
    let asked = round.drive.received();
    let downloads = asked.iter().filter(|asked| asked.path.contains(&original));
    assert_eq!(downloads.count(), 1);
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
    let another = NewRound::of(&pdf, "Roto.pdf", ORGANIZER, &guests).expect("cabe");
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
