//! Prueba de grada C de la firma como revisión incremental y de la comparación de dos versiones de un PDF, contra el puente real y el token (ADR-0014).

#[path = "native_cycle/revisions.rs"]
mod revisions;
#[path = "native_cycle/support.rs"]
mod support;

use rfirma_lib::signing::domain::{
    PadesRect, Placement, ResolvedPages, SigningChoice, VersionExtension,
};
use rfirma_lib::signing::version_extension;

use revisions::{a_long_pdf, a_stream, page_number, rewriting, signed_by, the_isolate, PAGES};
use support::{certificate_labelled, signing_certificate, PAGE_HEIGHT, PAGE_WIDTH};

const EXPIRED: &str = "FNMT-CADUCADO-99999999R";

fn invisible() -> SigningChoice {
    SigningChoice::for_the_site(false)
}

fn visible() -> SigningChoice {
    SigningChoice {
        placement: Some(Placement {
            rect: PadesRect {
                lower_left_x: 100,
                lower_left_y: 100,
                upper_right_x: 300,
                upper_right_y: 200,
            },
            pages: ResolvedPages::only_page(1),
        }),
        ..invisible()
    }
}

fn revision(pdf: &[u8], choice: &SigningChoice) -> Vec<u8> {
    signed_by(&signing_certificate(), pdf, choice, true)
}

fn judged(previous: &[u8], next: &[u8]) -> VersionExtension {
    version_extension(previous, next, &the_isolate()).expect("el puente debería comparar")
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_first_signature_as_an_incremental_revision_starts_with_the_whole_original() {
    let original = a_long_pdf();

    let signed = revision(&original, &invisible());

    assert!(signed.starts_with(&original));
    assert_eq!(judged(&original, &signed), VersionExtension::Extends);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn the_usual_first_signature_still_rewrites_the_document() {
    let original = a_long_pdf();

    let signed = signed_by(&signing_certificate(), &original, &invisible(), false);

    assert!(!signed.starts_with(&original));
    assert_eq!(
        judged(&original, &signed),
        VersionExtension::PreviousBytesLost
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn each_signature_extends_the_version_it_signs_over_an_expired_one_and_over_another_box() {
    let first = signed_by(&signing_certificate(), &a_long_pdf(), &visible(), false);
    let second = signed_by(&certificate_labelled(EXPIRED), &first, &invisible(), true);
    let third = revision(&second, &visible());

    assert_eq!(judged(&first, &second), VersionExtension::Extends);
    assert_eq!(judged(&second, &third), VersionExtension::Extends);
    assert_eq!(
        judged(&first, &third),
        VersionExtension::NotOneMoreSignature
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_change_slipped_in_before_signing_is_told_on_the_last_page_of_a_long_document() {
    let original = revision(&a_long_pdf(), &visible());
    let last = page_number(PAGES);

    let repainted = rewriting(&original, last + 1, a_stream("0 0 595 842 re f\n"));
    let annotated = rewriting(
        &original,
        last,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
             /Resources << >> /Contents {} 0 R /Annots [<< /Type /Annot /Subtype /FreeText \
             /Rect [50 50 200 100] /Contents (otro importe) >>] >>",
            last + 1
        ),
    );

    for tampered in [repainted, annotated] {
        assert_eq!(
            judged(&original, &revision(&tampered, &invisible())),
            VersionExtension::ContentChanged
        );
    }
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn what_the_bridge_cannot_compare_does_not_hold() {
    let verdict = judged(b"esto no es un PDF", b"esto no es un PDF, ni esto");

    assert_eq!(verdict, VersionExtension::NotComparable);
    assert!(!verdict.holds());
}
