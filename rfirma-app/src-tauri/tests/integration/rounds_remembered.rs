//! Recordar las rondas y saber cómo van, con el adaptador HTTP de verdad contra un Drive falso, la memoria de verdad en una carpeta temporal y un llavero en memoria (grada B, ADR-0014).

use crate::support::fake_drive;
use crate::support::round_machine;
use crate::support::round_on_drive;
use crate::support::versions_by_hand;

use fake_drive::GOOGLE_DATE;
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::application::following::{CompletedRound, SomeoneSigned};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::remembered::RoundStatus;
use rfirma_lib::rounds::{Outcome, Participant, RoundsRoot};
use rfirma_lib::signing::adapters::memory::Memory;
use rfirma_lib::signing::application::configuration_memory::Configuration;
use round_machine::{
    a_round, check, nobody_answers, only_one, open, organized_on, signs, the_original, told,
    who_signed, Machine, ANA, LUIS,
};
use round_on_drive::round_memory::FakeKeyring;
use round_on_drive::{DOCUMENT, GUESTS};
use versions_by_hand::{signed_over, ByHand};

const SEVEN_DAYS: u64 = 604_800;
const EIGHT_DAYS: u64 = 8 * 24 * 60 * 60;

fn how_it_goes(rounds: &RoundsRoot) -> (RoundStatus, usize) {
    let round = only_one(rounds);
    (round.status(), round.missing())
}

#[test]
fn a_created_round_and_an_opened_one_are_in_the_list_the_next_time_rfirma_starts() {
    let machine = Machine::new();
    let mine = organized_on(&machine);
    let theirs = a_round();
    open(&machine.started(&theirs.drive), &theirs);

    let listed = machine.started(&mine.drive).remembered.list();

    let told: Vec<_> = listed
        .iter()
        .map(|round| {
            let status = round.status();
            (
                round.document_name.as_str(),
                round.is_organized_here(),
                status,
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            (DOCUMENT, false, RoundStatus::AwaitsThePerson),
            (DOCUMENT, true, RoundStatus::AwaitsOthers),
        ]
    );
}

#[test]
fn pasting_the_link_again_does_not_repeat_the_round() {
    let machine = Machine::new();
    let round = a_round();
    let first = open(&machine.started(&round.drive), &round);

    let rounds = machine.started(&round.drive);
    let second = open(&rounds, &round);

    assert_eq!(first, second);
    assert_eq!(only_one(&rounds).id, first);
}

#[test]
fn the_link_cannot_be_read_on_disk() {
    let machine = Machine::new();
    let mine = organized_on(&machine);
    let theirs = a_round();
    open(&machine.started(&theirs.drive), &theirs);

    let on_disk = machine.everything_on_disk();
    assert!(!on_disk.is_empty());
    for round in [&mine, &theirs] {
        let (start, key) = round.link.split_once('#').expect("lleva clave");
        let invitation = start.rsplit('/').next().expect("lleva identificador");
        for private in ["rfirma://", "http", invitation, key, GUESTS[0], GUESTS[1]] {
            for (path, content) in &on_disk {
                assert!(
                    !content.contains(private),
                    "{} dice {private}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn without_a_keyring_the_round_opens_and_nothing_is_saved() {
    let machine = Machine {
        keyring: FakeKeyring::absent(),
        ..Machine::new()
    };
    let mine = organized_on(&machine);
    let rounds = machine.started(&mine.drive);

    open(&rounds, &mine);

    assert!(rounds.remembered.list().is_empty());
    assert!(machine.everything_on_disk().is_empty());
}

#[test]
fn neither_forgetting_the_activity_nor_turning_it_off_touches_the_rounds() {
    let machine = Machine::new();
    let round = a_round();
    let memory = Memory::at(&Paths::under(machine.home.path()));
    memory
        .remember_configuration(&Configuration {
            remember_activity: false,
            ..Configuration::default()
        })
        .expect("se guarda");

    open(&machine.started(&round.drive), &round);
    memory.forget_activity().expect("se olvida");
    memory
        .remember_configuration(&Configuration {
            remember_activity: false,
            ..Configuration::default()
        })
        .expect("se guarda");

    let rounds = machine.started(&round.drive);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 2));
    let id = only_one(&rounds).id;
    assert!(rounds.open_again(&id, &ByHand).is_ok());
}

#[test]
fn a_round_goes_through_every_status_of_the_list() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    rounds.remembered.note_the_person(&id, ANA);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 2));

    let first = signs(&round, 0, ANA, &the_original());
    check(&rounds);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsOthers, 1));

    round.drive.set_the_clock(GOOGLE_DATE + EIGHT_DAYS);
    check(&rounds);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::Expired, 1));

    round.drive.set_the_clock(GOOGLE_DATE);
    signs(&round, 1, LUIS, &first);
    open(&rounds, &round);
    round.drive.set_the_clock(GOOGLE_DATE + EIGHT_DAYS);
    check(&rounds);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::SignedByAll, 0));

    round.drive.delete_everything();
    check(&rounds);
    assert_eq!(how_it_goes(&rounds).0, RoundStatus::NoLongerShared);
}

#[test]
fn those_awaiting_the_person_go_first_and_then_the_newest() {
    let machine = Machine::new();
    let mut ids = Vec::new();
    for person in [Some(LUIS), Some(ANA), None, Some(ANA)] {
        let round = a_round();
        signs(&round, 0, ANA, &the_original());
        let rounds = machine.started(&round.drive);
        let id = open(&rounds, &round);
        if let Some(person) = person {
            rounds.remembered.note_the_person(&id, person);
        }
        ids.push(id);
    }

    let listed = machine.started(&a_round().drive).remembered.list();

    let listed: Vec<_> = listed.iter().map(|round| &round.id).collect();
    assert_eq!(listed, [&ids[2], &ids[0], &ids[3], &ids[1]]);
}

#[test]
fn whoever_signs_in_a_round_of_this_person_is_told_once_with_the_document() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    assert!(check(&rounds).is_none(), "nadie ha firmado todavía");
    signs(&round, 0, LUIS, &the_original());

    let news = check(&rounds).expect("ha firmado Luis");

    let id = only_one(&rounds).id;
    assert!(
        news.signed
            == [SomeoneSigned {
                id,
                document_name: DOCUMENT.to_owned(),
                name: GUESTS[1].to_owned(),
            }]
    );
    assert!(news.completed.is_empty(), "falta Ana");
    assert!(news.rounds == rounds.remembered.list());
    assert!(check(&rounds).is_none(), "ya se ha dicho");
}

fn the_only_one_completed(rounds: &RoundsRoot) -> Vec<CompletedRound> {
    vec![CompletedRound {
        id: only_one(rounds).id,
        document_name: DOCUMENT.to_owned(),
    }]
}

#[test]
fn a_round_of_somebody_else_that_is_completed_is_told_once_without_names() {
    for person in [Some(ANA), None] {
        let machine = Machine::new();
        let round = a_round();
        let rounds = machine.started(&round.drive);
        let id = open(&rounds, &round);
        if let Some(person) = person {
            rounds.remembered.note_the_person(&id, person);
        }
        let first = signs(&round, 0, ANA, &the_original());
        assert!(told(&rounds) == (vec![], vec![]));
        signs(&round, 1, LUIS, &first);

        assert!(told(&rounds) == (vec![], the_only_one_completed(&rounds)));
        assert!(check(&rounds).is_none(), "ya se ha dicho");
        assert!(check(&machine.started(&round.drive)).is_none());
    }
}

#[test]
fn a_round_of_this_person_completed_by_the_last_one_is_told_without_names() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let first = signs(&round, 0, LUIS, &the_original());
    check(&rounds);
    signs(&round, 1, ANA, &first);

    assert!(told(&rounds) == (vec![], the_only_one_completed(&rounds)));
}

#[test]
fn a_round_completed_by_several_while_rfirma_was_closed_is_told_once_on_starting() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let first = signs(&round, 0, LUIS, &the_original());
    signs(&round, 1, ANA, &first);
    let rounds = machine.started(&round.drive);

    assert!(told(&rounds) == (vec![], the_only_one_completed(&rounds)));
    assert!(check(&rounds).is_none(), "ya se ha dicho");
}

#[test]
fn a_completed_round_that_is_no_longer_shared_is_not_told_again() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    open(&rounds, &round);
    let first = signs(&round, 0, ANA, &the_original());
    signs(&round, 1, LUIS, &first);
    check(&rounds);
    round.drive.delete_everything();

    assert!(told(&rounds) == (vec![], vec![]));
}

#[test]
fn whoever_signed_while_rfirma_was_closed_is_told_on_starting() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    signs(&round, 0, LUIS, &the_original());

    assert_eq!(
        who_signed(check(&machine.started(&round.drive))),
        [GUESTS[1]]
    );
}

#[test]
fn in_a_round_of_somebody_else_the_change_is_marked_but_nobody_is_named() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    open(&rounds, &round);
    signs(&round, 0, LUIS, &the_original());

    let news = check(&rounds);

    assert!(who_signed(news).is_empty());
    assert!(only_one(&rounds).news);
}

#[test]
fn the_mark_of_a_change_lasts_until_the_round_is_opened() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    assert!(!only_one(&rounds).news);
    signs(&round, 0, LUIS, &the_original());
    check(&rounds);
    check(&rounds);

    let rounds = machine.started(&round.drive);
    let marked = only_one(&rounds);
    let opened = rounds.open_again(&marked.id, &ByHand);

    assert!(marked.news);
    assert!(opened.is_ok());
    assert!(!only_one(&rounds).news);
}

#[test]
fn without_connection_the_last_known_status_stays() {
    let machine = Machine::new();
    let round = a_round();
    signs(&round, 0, ANA, &the_original());
    open(&machine.started(&round.drive), &round);
    let mut rounds = machine.started(&round.drive);
    rounds.drive = nobody_answers();

    let news = check(&rounds);

    assert!(news.is_none());
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 1));
    let id = only_one(&rounds).id;
    let failure = rounds.open_again(&id, &ByHand).err().expect("no se abre");
    assert_eq!(failure.situation(), Situation::Unreachable);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 1));
}

#[test]
fn opening_a_round_that_is_no_longer_shared_leaves_it_told_in_the_list() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    round.drive.delete_everything();

    let failure = rounds.open_again(&id, &ByHand).err().expect("no se abre");

    assert_eq!(failure.situation(), Situation::LinkGone);
    assert_eq!(how_it_goes(&rounds).0, RoundStatus::NoLongerShared);
}

#[test]
fn a_round_of_somebody_else_is_taken_off_the_list_with_its_link_and_the_message_brings_it_back() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);

    rounds.forget(&id).expect("se quita");

    assert!(rounds.remembered.list().is_empty());
    assert!(rounds.opened.get(&id).is_err());
    assert_eq!(
        rounds.open_again(&id, &ByHand).err().map(|e| e.situation()),
        Some(Situation::LinkLost)
    );
    assert_eq!(open(&rounds, &round), id);
    assert_eq!(only_one(&rounds).id, id);
}

#[test]
fn a_round_of_this_person_is_not_taken_off_the_list_while_it_is_shared() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let id = only_one(&rounds).id;

    assert!(rounds.forget(&id).is_err());

    assert_eq!(only_one(&rounds).id, id);
    assert!(machine
        .started(&round.drive)
        .remembered
        .link_of(&id)
        .is_ok());
}

#[test]
fn a_round_of_this_person_that_is_no_longer_shared_is_taken_off_the_list_with_its_link() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let id = only_one(&rounds).id;
    round.drive.delete_everything();
    check(&rounds);
    assert_eq!(how_it_goes(&rounds).0, RoundStatus::NoLongerShared);

    rounds.forget(&id).expect("se quita");

    assert!(rounds.remembered.list().is_empty());
    let reopened = machine.started(&round.drive);
    assert_eq!(
        reopened
            .remembered
            .link_of(&id)
            .err()
            .map(|e| e.situation()),
        Some(Situation::LinkLost)
    );
}

#[test]
fn a_round_of_this_person_whose_link_is_refused_is_still_shared() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let (id, before) = (only_one(&rounds).id, how_it_goes(&rounds));
    round.drive.refuses_the_link();

    check(&rounds);

    assert_eq!(how_it_goes(&rounds), before);
    assert!(rounds.forget(&id).is_err());
}

#[test]
fn opening_a_round_of_this_person_whose_link_is_refused_leaves_it_as_shared() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let (id, before) = (only_one(&rounds).id, how_it_goes(&rounds));
    round.drive.refuses_the_link();

    assert!(rounds.open_again(&id, &ByHand).is_err());

    assert_eq!(how_it_goes(&rounds), before);
}

#[test]
fn a_round_of_somebody_else_whose_link_is_refused_is_no_longer_shared() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    open(&rounds, &round);
    round.drive.refuses_the_link();

    check(&rounds);

    assert_eq!(how_it_goes(&rounds).0, RoundStatus::NoLongerShared);
}

#[test]
fn if_the_keyring_does_not_answer_the_round_is_not_forgotten() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    let rounds = machine.started(&round.drive);
    machine.keyring.fail_with(Some(KeyringError::NoKeyring));

    let failure = rounds.forget(&id).expect_err("no se quita");

    assert_eq!(failure.situation(), Situation::KeyringClosed);
    assert_eq!(only_one(&rounds).id, id);
}

#[test]
fn a_remembered_round_is_brought_up_to_date_even_if_the_keyring_no_longer_answers() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    open(&rounds, &round);
    signs(&round, 0, LUIS, &the_original());
    machine.keyring.fail_with(Some(KeyringError::NoKeyring));

    open(&rounds, &round);

    assert_eq!(how_it_goes(&rounds).1, 1);
}

#[test]
fn signing_leaves_the_list_up_to_date_without_waiting_for_the_check() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    rounds.remembered.note_the_person(&id, ANA);

    let outcome: Result<_, RoundError> = rounds.sign(
        &id,
        &ByHand,
        &|_| Participant::ToSign(ANA),
        &|_| {},
        &|version| Ok(signed_over(version, "2026-03-10T09", GUESTS[0])),
    );

    assert_eq!(outcome, Ok(Outcome::Signed));
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsOthers, 1));
    assert!(!only_one(&rounds).news);
    assert!(check(&rounds).is_none(), "no es novedad para quien firma");
}

#[test]
fn whoever_puts_the_last_signature_is_not_told_that_it_is_complete() {
    let machine = Machine::new();
    let round = a_round();
    signs(&round, 0, LUIS, &the_original());
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);

    let outcome: Result<_, RoundError> = rounds.sign(
        &id,
        &ByHand,
        &|_| Participant::ToSign(ANA),
        &|_| {},
        &|version| Ok(signed_over(version, "2026-03-11T09", GUESTS[0])),
    );

    assert_eq!(outcome, Ok(Outcome::Signed));
    assert_eq!(how_it_goes(&rounds).0, RoundStatus::SignedByAll);
    assert!(check(&rounds).is_none());
}

#[test]
fn only_the_organizer_gets_back_what_the_message_says() {
    let machine = Machine::new();
    let mine = organized_on(&machine);
    let theirs = a_round();
    let their_id = open(&machine.started(&theirs.drive), &theirs);
    let rounds = machine.started(&mine.drive);
    let my_id = rounds
        .remembered
        .list()
        .into_iter()
        .find(|round| round.is_organized_here())
        .expect("está")
        .id;

    let again = rounds.remembered.to_share_again(&my_id).expect("se da");

    assert_eq!(again.link.to_string(), mine.link);
    assert_eq!(again.expires_at, GOOGLE_DATE + SEVEN_DAYS);
    assert!(rounds.remembered.to_share_again(&their_id).is_err());
    machine.keyring.lose_everything();
    let lost = machine
        .started(&mine.drive)
        .remembered
        .to_share_again(&my_id);
    assert_eq!(
        lost.err().map(|error| error.situation()),
        Some(Situation::LinkLost)
    );
}

#[test]
fn without_a_keyring_the_open_round_still_gives_the_message_back() {
    let mine = organized_on(&Machine::new());
    let machine = Machine {
        keyring: FakeKeyring::absent(),
        ..Machine::new()
    };
    let rounds = machine.started(&mine.drive);
    let id = open(&rounds, &mine);

    let again = rounds.share_again(&id).expect("se da");

    assert_eq!(again.link.to_string(), mine.link);
    assert_eq!(again.expires_at, GOOGLE_DATE + SEVEN_DAYS);
}
