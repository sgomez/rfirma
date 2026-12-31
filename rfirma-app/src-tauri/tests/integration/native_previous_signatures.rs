//! Prueba de grada C del informe de firmas previas contra el puente real (ADR-0014).

use base64::Engine;
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation};
use rfirma_lib::signing::domain::document_signatures::{Tone, Validity};

use crate::support::native_cycle::{a_cycle_of, a_one_page_pdf, bridge, signing_certificate};
use crate::support::revisions::{a_long_pdf, last_table_of};

/// La versión del encabezado entra en el `/ByteRange`: el resumen de la firma deja de cuadrar.
fn with_the_signed_bytes_altered(pdf: &[u8]) -> Vec<u8> {
    const HEADER: &[u8] = b"%PDF-1.";

    let at = pdf
        .windows(HEADER.len())
        .position(|window| window == HEADER)
        .expect("el encabezado tiene que estar")
        + HEADER.len();
    let mut altered = pdf.to_vec();
    altered[at] = if altered[at] == b'7' { b'4' } else { b'7' };
    altered
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn the_bridge_reports_the_signer_and_the_signing_time_of_a_pades_signature() {
    let bridge = bridge();
    let signed = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let document_b64 = base64::engine::general_purpose::STANDARD.encode(&signed);

    let report = bridge.previous_signatures(&document_b64).unwrap();

    assert_eq!(report.count(), 1);
    let signature = &report.signatures()[0];
    assert_eq!(signature.id_number, "IDCES-99999999R");
    assert_eq!(signature.organization_identifier, None);
    assert!(
        signature.signing_time.is_some(),
        "el puente debería devolver el instante de la firma"
    );
    assert_eq!(signature.validity, Validity::Valid);
    assert_eq!(report.warning_count(), 0);
    assert_eq!(report.tone(), Tone::Information);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_pades_signature_broken_after_signing_is_ko_and_warns_with_attention() {
    let bridge = bridge();
    let signed = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let altered = with_the_signed_bytes_altered(&signed);
    let document_b64 = base64::engine::general_purpose::STANDARD.encode(&altered);

    let report = bridge.previous_signatures(&document_b64).unwrap();

    assert_eq!(report.count(), 1);
    let signature = &report.signatures()[0];
    assert_eq!(signature.validity, Validity::Invalid);
    assert_eq!(report.warning_count(), 1);
    assert_eq!(report.tone(), Tone::Attention);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn whoever_has_signed_organizes_a_round_signing_and_everybody_else_without_signing() {
    use rfirma_lib::rounds::{organizer_of, Organizer, Ownership};

    let bridge = bridge();
    let signed = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let certificates = [signing_certificate()];
    let organizer_with = |pdf: &[u8], certificates| {
        let ownership = Ownership {
            certificates,
            just_signed: false,
        };
        organizer_of(pdf, &bridge, ownership).expect("el puente lee las firmas")
    };

    let Some(Organizer::Signing(name)) = organizer_with(&signed, &certificates) else {
        panic!("la firma es suya");
    };

    assert!(name.contains("99999999R"), "{name}");
    let without_signing = Some(Organizer::WithoutSigning);
    assert_eq!(organizer_with(&signed, &[]), without_signing);
    assert_eq!(
        organizer_with(&a_one_page_pdf(), &certificates),
        without_signing
    );
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_document_with_a_broken_reference_table_is_not_shared() {
    use rfirma_lib::rounds::{organizer_of, Organizer, Ownership};

    let bridge = bridge();
    let organizer = |pdf: &[u8]| {
        let nobody = Ownership {
            certificates: &[],
            just_signed: false,
        };
        organizer_of(pdf, &bridge, nobody).expect("el puente contesta")
    };
    let whole = a_long_pdf();
    let table = last_table_of(&whole).to_string();
    let mut broken = whole.clone();
    let pointer = broken.len() - "\n%%EOF\n".len() - table.len();
    broken[pointer] = b'9';

    assert_eq!(organizer(&whole), Some(Organizer::WithoutSigning));
    assert_eq!(organizer(&broken), None);
}
