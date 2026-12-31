//! Una ronda por una conexión lenta o parada, con el adaptador HTTP de verdad contra un Drive falso que adelanta su reloj con cada trozo que mueve (grada B, ADR-0014).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::support::fake_drive::{Behaviour, FakeDrive};
use crate::support::round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use crate::support::versions_by_hand::{signed_over, ByHand};

use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::round::{NewRound, LARGEST_DOCUMENT};
use rfirma_lib::rounds::{Outcome, Participant};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const ANA: usize = 1;
const MEGABYTE: usize = 1024 * 1024;

/// Ocho megas tardan más de tres minutos.
const SLOW: usize = 40 * 1024;
/// Dos megas tardan más de media hora.
const STUCK: usize = 1000;

fn a_document_of(size: usize) -> Vec<u8> {
    let page = [vec![b'x'; size], b"\n".to_vec()].concat();
    signed_over(&page, "2026-03-10T08", ORGANIZER)
}

fn share(drive: &FakeDrive, pdf: &[u8]) -> Result<String, RoundError> {
    let guests = GUESTS.map(str::to_owned);
    let round = NewRound::of(pdf, DOCUMENT, Some(ORGANIZER), &guests)?;
    let created = rounds_on(drive).create(&round, &|_| {})?;
    Ok(created.link.to_string())
}

#[test]
fn a_slow_connection_that_moves_gets_to_the_end() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    drive.goes_at(SLOW);
    let pdf = a_document_of(8 * MEGABYTE);

    let link = share(&drive, &pdf).expect("la subida llega al final");
    let rounds = rounds_on(&drive);
    let (id, open) = rounds
        .open(&link, &ByHand)
        .unwrap_or_else(|error| panic!("la descarga llega al final: {error}"));
    assert!(open.standing.latest == pdf);
    let outcome = rounds.sign::<RoundError>(
        &id,
        &ByHand,
        &|_| Participant::ToSign(ANA),
        &|_| {},
        &|version| Ok(signed_over(version, "2026-03-10T09", GUESTS[0])),
    );

    assert_eq!(outcome.expect("la firma llega"), Outcome::Signed);
}

#[test]
fn a_download_that_does_not_move_is_told_as_no_connection() {
    let round = RoundOnDrive::of(&a_document_of(2 * MEGABYTE), ORGANIZER);
    round.drive.goes_at(STUCK);

    let result = rounds_on(&round.drive).open(&round.link, &ByHand);

    let error = result.err().expect("no se abre");
    assert_eq!(error.situation(), Situation::Unreachable);
}

#[test]
fn an_upload_that_does_not_move_is_told_as_no_connection_and_leaves_nothing() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    drive.goes_at(STUCK);
    let pdf = a_document_of(9 * MEGABYTE);

    let error = share(&drive, &pdf).expect_err("no se comparte");

    assert_eq!(error.situation(), Situation::Unreachable);
    assert_eq!(drive.stored(), []);
    drive.goes_at_full_speed();
    assert!(share(&drive, &pdf).is_ok(), "se puede reintentar");
}

#[test]
fn the_last_guest_signs_the_largest_document_on_a_slow_connection() {
    let guests: Vec<_> = (1..=9).map(|guest| format!("INVITADO {guest}")).collect();
    let names: Vec<_> = guests.iter().map(String::as_str).collect();
    let signed = signed_over(b"\n", "2026-03-10T08", ORGANIZER).len();
    let original = a_document_of(LARGEST_DOCUMENT - signed);
    let round = RoundOnDrive::with_guests(&original, ORGANIZER, &names);
    let mut latest = original;
    for (turn, name) in names[..8].iter().enumerate() {
        round.reserve(turn, turn + 1, &latest, 60);
        latest = signed_over(&latest, &format!("2026-03-10T09:0{turn}"), name);
        round.upload(turn, &latest);
    }
    round.drive.goes_at(SLOW);

    let rounds = rounds_on(&round.drive);
    let (id, open) = rounds
        .open(&round.link, &ByHand)
        .unwrap_or_else(|error| panic!("se abre: {error}"));
    assert_eq!(open.standing.signed.len(), 8);
    let tries = AtomicUsize::new(0);
    let outcome = rounds.sign::<RoundError>(
        &id,
        &ByHand,
        &|_| {
            let tries = tries.fetch_add(1, Ordering::SeqCst);
            assert!(tries < 3, "el turno caduca siempre antes de tenerlo");
            Participant::ToSign(9)
        },
        &|_| {},
        &|version| Ok(signed_over(version, "2026-03-10T10", names[8])),
    );

    assert_eq!(outcome.expect("la firma llega"), Outcome::Signed);
}

#[test]
fn a_turn_taken_after_a_slow_download_starts_when_it_is_taken() {
    let original = a_document_of(LARGEST_DOCUMENT / 2);
    let round = RoundOnDrive::of(&original, ORGANIZER);
    let rounds = rounds_on(&round.drive);
    let (id, _) = rounds
        .open(&round.link, &ByHand)
        .unwrap_or_else(|error| panic!("se abre: {error}"));
    round.reserve(0, ANA, &original, 60);
    let signed_by_ana = signed_over(&original, "2026-03-10T09", GUESTS[0]);
    round.upload(0, &signed_by_ana);
    round.drive.goes_at(SLOW);

    let left = Mutex::new(0);
    let outcome = rounds.sign::<RoundError>(
        &id,
        &ByHand,
        &|_| Participant::ToSign(2),
        &|_| {},
        &|version| {
            let turn = rounds
                .opened
                .get(&id)?
                .turn_ends_at()
                .expect("tiene el turno");
            *left.lock().expect("nadie revienta") = turn - round.drive.now();
            Ok(signed_over(version, "2026-03-10T10", GUESTS[1]))
        },
    );

    assert_eq!(outcome.expect("la firma llega"), Outcome::Signed);
    let left = *left.lock().expect("nadie revienta");
    assert!(left > 600, "le quedan {left} segundos de turno");
}

#[test]
fn an_upload_whose_server_stops_reading_fails_without_waiting_for_the_whole_file() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    drive.stops_reading_at(MEGABYTE);
    let mut rounds = rounds_on(&drive);
    rounds.drive.part_patience = Duration::from_secs(2);
    let pdf = a_document_of(6 * MEGABYTE);
    let guests = GUESTS.map(str::to_owned);
    let round = NewRound::of(&pdf, DOCUMENT, Some(ORGANIZER), &guests).expect("cabe");
    let started = Instant::now();

    let error = rounds.create(&round, &|_| {}).expect_err("no se comparte");

    assert_eq!(error.situation(), Situation::Unreachable);
    assert!(started.elapsed() < Duration::from_secs(60));
    assert_eq!(drive.stored(), []);
}
