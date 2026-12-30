//! Recordar las rondas y saber cómo van, con el adaptador HTTP de verdad contra un Drive falso, la memoria de verdad en una carpeta temporal y un llavero en memoria (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;
#[path = "support/versions_by_hand.rs"]
mod versions_by_hand;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use fake_drive::{FakeDrive, GOOGLE_DATE};
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::application::following::{RoundNews, SomeoneSigned};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::remembered::{RememberedRound, RoundStatus};
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::{keep_checking, Outcome, Participant, RoundsRoot};
use rfirma_lib::signing::adapters::memory::Memory;
use rfirma_lib::signing::application::configuration_memory::Configuration;
use round_on_drive::round_memory::{remembered_in, FakeKeyring};
use round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use tempfile::TempDir;
use versions_by_hand::{signed_over, ByHand};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const ANA: usize = 1;
const LUIS: usize = 2;
const SEVEN_DAYS: u64 = 604_800;
const EIGHT_DAYS: u64 = 8 * 24 * 60 * 60;

/// Un equipo: su carpeta personal y su llavero, que sobreviven a cerrar rFirma.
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

    /// rFirma recién abierto en este equipo.
    fn started(&self, drive: &FakeDrive) -> RoundsRoot {
        RoundsRoot {
            remembered: remembered_in(self.home.path(), &self.keyring),
            ..rounds_on(drive)
        }
    }

    fn everything_on_disk(&self) -> Vec<(PathBuf, String)> {
        files_under(self.home.path())
    }
}

fn files_under(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("la carpeta existe") {
        let path = entry.expect("se lee").path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            let bytes = std::fs::read(&path).expect("se lee");
            found.push((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    found
}

fn the_original() -> Vec<u8> {
    signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER)
}

fn a_round() -> RoundOnDrive {
    RoundOnDrive::of(&the_original(), ORGANIZER)
}

/// La ronda que organiza este equipo.
fn organized_on(machine: &Machine) -> RoundOnDrive {
    let drive = FakeDrive::that(fake_drive::Behaviour::Ordinary);
    let guests = GUESTS.map(str::to_owned);
    let pdf = the_original();
    let round = NewRound::of(&pdf, DOCUMENT, ORGANIZER, &guests).expect("cabe");
    let created = machine
        .started(&drive)
        .create(&round, &|_| {})
        .expect("la ronda se crea");
    let link = created.link.to_string();
    RoundOnDrive { drive, link }
}

/// Firma en ese turno sobre esa versión y devuelve la nueva.
fn signs(round: &RoundOnDrive, turn: usize, signer: usize, base: &[u8]) -> Vec<u8> {
    let version = signed_over(base, &format!("2026-03-1{turn}T09"), GUESTS[signer - 1]);
    round.reserve(turn, signer, base, 5);
    round.upload(turn, &version);
    version
}

fn open(rounds: &RoundsRoot, round: &RoundOnDrive) -> String {
    match rounds.open(&round.link, &ByHand) {
        Ok((id, _)) => id,
        Err(error) => panic!("se abre: {error}"),
    }
}

fn only_one(rounds: &RoundsRoot) -> RememberedRound {
    let mut listed = rounds.remembered.list();
    assert_eq!(listed.len(), 1);
    listed.remove(0)
}

fn how_it_goes(rounds: &RoundsRoot) -> (RoundStatus, usize) {
    let round = only_one(rounds);
    (round.status(), round.missing())
}

fn who_signed(news: Option<RoundNews>) -> Vec<String> {
    news.expect("ha cambiado")
        .signed
        .into_iter()
        .map(|signed| signed.name)
        .collect()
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
    assert_eq!(machine.keyring.kept().len(), 1);
}

#[test]
fn the_link_is_only_in_the_keyring() {
    let machine = Machine::new();
    let mine = organized_on(&machine);
    let theirs = a_round();
    open(&machine.started(&theirs.drive), &theirs);

    let kept = machine.keyring.kept();

    let on_disk = machine.everything_on_disk();
    assert!(!on_disk.is_empty());
    for round in [&mine, &theirs] {
        assert!(kept.values().any(|secret| *secret == round.link));
        let (start, key) = round.link.split_once('#').expect("lleva clave");
        let invitation = start.rsplit('/').next().expect("lleva identificador");
        let names = kept.keys().cloned().collect::<String>();
        for private in ["rfirma://", "http", invitation, key, GUESTS[0], GUESTS[1]] {
            assert!(!names.contains(private));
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
    rounds.check(&ByHand);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsOthers, 1));

    round.drive.set_the_clock(GOOGLE_DATE + EIGHT_DAYS);
    rounds.check(&ByHand);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::Expired, 1));

    round.drive.set_the_clock(GOOGLE_DATE);
    signs(&round, 1, LUIS, &first);
    open(&rounds, &round);
    round.drive.set_the_clock(GOOGLE_DATE + EIGHT_DAYS);
    rounds.check(&ByHand);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::SignedByAll, 0));

    round.drive.delete_everything();
    rounds.check(&ByHand);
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
    assert!(rounds.check(&ByHand).is_none(), "nadie ha firmado todavía");
    let first = signs(&round, 0, LUIS, &the_original());

    let news = rounds.check(&ByHand).expect("ha firmado Luis");

    let id = only_one(&rounds).id;
    assert!(
        news.signed
            == [SomeoneSigned {
                id,
                document_name: DOCUMENT.to_owned(),
                name: GUESTS[1].to_owned(),
            }]
    );
    assert!(news.rounds == rounds.remembered.list());
    assert!(rounds.check(&ByHand).is_none(), "ya se ha dicho");
    signs(&round, 1, ANA, &first);
    assert_eq!(who_signed(rounds.check(&ByHand)), [GUESTS[0]]);
}

#[test]
fn whoever_signed_while_rfirma_was_closed_is_told_on_starting() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    signs(&round, 0, LUIS, &the_original());

    assert_eq!(
        who_signed(machine.started(&round.drive).check(&ByHand)),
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

    let news = rounds.check(&ByHand);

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
    rounds.check(&ByHand);
    rounds.check(&ByHand);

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

    let news = rounds.check(&ByHand);

    assert!(news.is_none());
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 1));
    let id = only_one(&rounds).id;
    let failure = rounds.open_again(&id, &ByHand).err().expect("no se abre");
    assert_eq!(failure.situation(), Situation::Unreachable);
    assert_eq!(how_it_goes(&rounds), (RoundStatus::AwaitsThePerson, 1));
}

fn nobody_answers() -> rfirma_lib::rounds::adapters::drive::DriveService {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("hay puerto");
    let gone = listener.local_addr().expect("tiene direccion");
    let mut service = a_round().drive.service();
    service.api = format!("http://{gone}");
    service.download = format!("http://{gone}/uc");
    service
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
fn a_round_that_has_not_changed_is_checked_without_downloading_the_document_again() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    rounds.check(&ByHand);
    let original = round.invitation().original;
    let downloads = || {
        let asked = round.drive.received();
        asked
            .iter()
            .filter(|asked| asked.path.contains(&original))
            .count()
    };
    let before = downloads();

    rounds.check(&ByHand);
    assert_eq!(downloads(), before);

    round.reserve(0, LUIS, &the_original(), 5);
    rounds.check(&ByHand);
    round.drive.set_the_clock(GOOGLE_DATE + 3_600);
    rounds.check(&ByHand);
    let late = signed_over(&the_original(), "2026-03-10T09", GUESTS[1]);
    round.upload(0, &late);

    assert_eq!(who_signed(rounds.check(&ByHand)), [GUESTS[1]]);
}

#[test]
fn a_round_of_somebody_else_is_taken_off_the_list_with_its_link_and_the_message_brings_it_back() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);

    rounds.forget(&id).expect("se quita");

    assert!(rounds.remembered.list().is_empty());
    assert!(machine.keyring.kept().is_empty());
    assert!(rounds.opened.get(&id).is_err());
    assert_eq!(
        rounds.open_again(&id, &ByHand).err().map(|e| e.situation()),
        Some(Situation::LinkLost)
    );
    assert_eq!(open(&rounds, &round), id);
    assert_eq!(only_one(&rounds).id, id);
}

#[test]
fn a_round_of_this_person_is_not_taken_off_the_list() {
    let machine = Machine::new();
    let round = organized_on(&machine);
    let rounds = machine.started(&round.drive);
    let id = only_one(&rounds).id;

    assert!(rounds.forget(&id).is_err());

    assert_eq!(only_one(&rounds).id, id);
    assert_eq!(machine.keyring.kept().len(), 1);
}

#[test]
fn if_the_keyring_does_not_answer_the_round_is_not_forgotten() {
    let machine = Machine::new();
    let round = a_round();
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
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
    assert!(
        rounds.check(&ByHand).is_none(),
        "no es novedad para quien firma"
    );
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

#[test]
fn whoever_denies_the_keyring_is_not_asked_again_by_the_periodic_check() {
    let machine = Machine::new();
    let round = a_round();
    open(&machine.started(&round.drive), &round);
    let rounds = machine.started(&round.drive);
    machine.keyring.fail_with(Some(KeyringError::AccessDenied));
    let before = machine.keyring.times_asked();

    rounds.check(&ByHand);
    rounds.check(&ByHand);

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
    let told = RefCell::new(Vec::new());

    keep_checking(
        || rounds.check(&ByHand),
        || {
            waits.set(waits.get() + 1);
            if waits.get() == 2 {
                signs(&round, 1, ANA, &first);
            }
            waits.get() < 4
        },
        |news| {
            told.borrow_mut()
                .push((waits.get(), news.rounds[0].missing()))
        },
    );

    assert_eq!(told.into_inner(), [(0, 1), (2, 0)]);
    assert_eq!(waits.get(), 4);
}
