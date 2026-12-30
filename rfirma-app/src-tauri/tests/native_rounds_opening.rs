//! Prueba de grada C de una ronda abierta con firmas de verdad: el token firma, el puente juzga cada versión y el Drive es el falso (ADR-0014).

#[allow(dead_code)]
#[path = "integration/support/fake_drive.rs"]
mod fake_drive;
#[path = "native_cycle/revisions.rs"]
mod revisions;
#[allow(dead_code)]
#[allow(dead_code)]
#[path = "integration/support/round_memory.rs"]
pub mod round_memory;
#[allow(dead_code)]
#[path = "integration/support/round_on_drive.rs"]
mod round_on_drive;
#[path = "native_cycle/support.rs"]
mod support;

use std::sync::Arc;

use rfirma_lib::identity::domain::certificate::TokenCertificate;
use rfirma_lib::identity::domain::holder::holder_of;
use rfirma_lib::rounds::adapters::versions::BridgeVersions;
use rfirma_lib::rounds::{participant_of, OpenRound, Participant};
use rfirma_lib::signing::domain::SigningChoice;

use revisions::{a_long_pdf, a_stream, page_number, rewriting, signed_by, the_isolate, PAGES};
use round_on_drive::{rounds_on, RoundOnDrive};
use support::{certificate_labelled, signing_certificate};

const EXPIRED: &str = "FNMT-CADUCADO-99999999R";

fn signed(certificate: &TokenCertificate, pdf: &[u8]) -> Vec<u8> {
    signed_by(certificate, pdf, &SigningChoice::for_the_site(false), true)
}

fn opened(round: &RoundOnDrive) -> Arc<OpenRound> {
    match rounds_on(&round.drive).open(&round.link, &BridgeVersions(&the_isolate())) {
        Ok((_, open)) => open,
        Err(error) => panic!("se abre: {error}"),
    }
}

fn a_round_signed_by(organizer: &TokenCertificate) -> (RoundOnDrive, Vec<u8>) {
    let original = signed(organizer, &a_long_pdf());
    let (name, _) = holder_of(organizer.subject().as_deref());
    (RoundOnDrive::of(&original, &name), original)
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_real_signature_counts_and_its_certificate_is_recognized() {
    let (organizer, guest) = (signing_certificate(), certificate_labelled(EXPIRED));
    let (round, original) = a_round_signed_by(&organizer);
    round.reserve(0, 2, &original, 5);
    let version = signed(&guest, &original);
    round.upload(0, &version);

    let open = opened(&round);

    assert!(open.standing.latest == version);
    assert_eq!(open.signatures.count(), 2);
    assert_eq!(open.pending(), [1]);
    assert_eq!(
        participant_of(&open, Some(&guest), None, None),
        Participant::AlreadySigned(2)
    );
    assert_eq!(
        participant_of(&open, Some(&organizer), None, None),
        Participant::AlreadySigned(0)
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_real_signature_over_changed_content_does_not_count() {
    let (organizer, guest) = (signing_certificate(), certificate_labelled(EXPIRED));
    let (round, original) = a_round_signed_by(&organizer);
    let repainted = rewriting(
        &original,
        page_number(PAGES) + 1,
        a_stream("0 0 595 842 re f\n"),
    );
    round.reserve(0, 2, &original, 5);
    round.upload(0, &signed(&guest, &repainted));

    let open = opened(&round);

    assert!(open.standing.latest == original);
    assert_eq!(open.pending(), [1, 2]);
}
