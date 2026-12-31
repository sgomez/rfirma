//! Lo que puede ocupar el PDF de una ronda y sus versiones, contra el Drive falso (grada B, ADR-0014).

use crate::support::fake_drive::{Behaviour, FakeDrive};
use crate::support::round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use crate::support::versions_by_hand::{signed_over, ByHand};

use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::domain::version::sha256_of;
use rfirma_lib::rounds::{Outcome, Participant};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const DATE: &str = "2026-03-10T08";
const MEGABYTE: usize = 1024 * 1024;
const LIMIT: usize = 25 * MEGABYTE;

/// Un PDF firmado por quien organiza que ocupa exactamente `size` bytes.
fn a_document_of(size: usize) -> Vec<u8> {
    let signature = signed_over(b"\n", DATE, ORGANIZER).len();
    let page = [vec![b'x'; size - signature], b"\n".to_vec()].concat();
    signed_over(&page, DATE, ORGANIZER)
}

/// Una ronda cuyo original ha cambiado por otro quien tiene la clave.
fn a_round_whose_original_is(original: &[u8]) -> RoundOnDrive {
    let round = RoundOnDrive::of(&a_document_of(MEGABYTE), ORGANIZER);
    let mut invitation = round.invitation();
    round.write(&invitation.original, original);
    invitation.sha256 = sha256_of(original);
    round.replace_the_invitation(&serde_json::to_vec(&invitation).expect("se escribe"));
    round
}

fn refusal_to_open(round: &RoundOnDrive) -> Option<Situation> {
    let opened = rounds_on(&round.drive).open(&round.link, &ByHand);
    opened.err().map(|error| error.situation())
}

/// Lo que ocupa la versión que se ve tras subir Ana una de `size` bytes.
fn seen_after_uploading_a_version_of(size: usize) -> usize {
    let original = a_document_of(MEGABYTE);
    let round = RoundOnDrive::of(&original, ORGANIZER);
    let unnamed = signed_over(&original, DATE, "").len();
    let version = signed_over(&original, DATE, &"x".repeat(size - unnamed));
    round.reserve(0, 1, &original, 60);
    round.upload(0, &version);
    let (_, open) = rounds_on(&round.drive)
        .open(&round.link, &ByHand)
        .unwrap_or_else(|error| panic!("se abre: {error}"));
    open.standing.latest.len()
}

#[test]
fn a_pdf_of_exactly_the_limit_is_shared_signed_by_the_guests_and_saved() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let pdf = a_document_of(LIMIT);
    let guests = GUESTS.map(str::to_owned);
    let round = NewRound::of(&pdf, DOCUMENT, Some(ORGANIZER), &guests).expect("cabe");
    let created = rounds_on(&drive).create(&round, &|_| {}).expect("se crea");
    let link = created.link.to_string();

    let mut last_handle = None;
    for (signer, name) in (1..).zip(GUESTS) {
        let rounds = rounds_on(&drive);
        let (id, _) = rounds
            .open(&link, &ByHand)
            .unwrap_or_else(|error| panic!("se abre: {error}"));
        let outcome = rounds.sign::<RoundError>(
            &id,
            &ByHand,
            &|_| Participant::ToSign(signer),
            &|_| {},
            &|version| Ok(signed_over(version, DATE, name)),
        );
        assert_eq!(outcome.expect("la firma llega"), Outcome::Signed);
        last_handle = Some((rounds, id));
    }

    let (rounds, id) = last_handle.expect("hay invitados");
    let saved = rounds
        .save_signed_by_all(&id, &ByHand, |_, pdf| Ok::<_, RoundError>(pdf.to_vec()))
        .expect("se guarda");
    let expected = signed_over(&signed_over(&pdf, DATE, GUESTS[0]), DATE, GUESTS[1]);
    assert!(saved == expected);
}

#[test]
fn one_byte_over_the_limit_is_refused_at_creation_and_leaves_nothing_in_drive() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let pdf = a_document_of(LIMIT + 1);
    let guests = GUESTS.map(str::to_owned);

    let result = NewRound::of(&pdf, DOCUMENT, Some(ORGANIZER), &guests)
        .and_then(|round| rounds_on(&drive).create(&round, &|_| {}));

    let error = result.expect_err("no se comparte");
    assert_eq!(error.situation(), Situation::DocumentTooLarge);
    assert_eq!(drive.stored(), []);
}

#[test]
fn a_link_whose_original_is_over_the_limit_is_not_accepted() {
    let at_the_limit = a_round_whose_original_is(&a_document_of(LIMIT));
    let over_it = a_round_whose_original_is(&a_document_of(LIMIT + 1));

    assert_eq!(refusal_to_open(&at_the_limit), None);
    assert_eq!(refusal_to_open(&over_it), Some(Situation::LinkGone));
}

#[test]
fn an_enormous_original_is_refused_without_downloading_it_whole() {
    let round = a_round_whose_original_is(&a_document_of(60 * MEGABYTE));
    let speed = 40 * 1024;
    round.drive.goes_at(speed);
    let before = round.drive.now();

    assert_eq!(refusal_to_open(&round), Some(Situation::LinkGone));
    let whole = (60 * MEGABYTE / speed) as u64;
    assert!(round.drive.now() - before < whole);
}

#[test]
fn a_version_of_double_the_limit_counts_and_one_byte_more_does_not() {
    assert_eq!(seen_after_uploading_a_version_of(2 * LIMIT), 2 * LIMIT);
    assert_eq!(seen_after_uploading_a_version_of(2 * LIMIT + 1), MEGABYTE);
}
