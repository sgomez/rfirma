//! Una ronda por una conexión lenta o parada, con el adaptador HTTP de verdad contra un Drive falso que adelanta su reloj con cada trozo que mueve (grada B, ADR-0014).

use crate::support::fake_drive::{Behaviour, FakeDrive};
use crate::support::round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use crate::support::versions_by_hand::{signed_over, ByHand};

use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::round::NewRound;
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
