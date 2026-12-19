//! Ciclo nativo CAdES, XAdES y PAdES con el NIE de curva elíptica, y el filtro de la sede por su `serialNumber` (ADR-0001, ADR-0014).

#[path = "native_cycle/support.rs"]
mod support;

use base64::Engine;
use rfirma_lib::signing::domain::bridge::{
    FilterRequest, Format, SignatureOperation, XadesVariant,
};

use support::{
    a_cycle_signed_by, a_one_page_pdf, bridge, certificate_labelled,
    ecdsa_composed_for_the_ec_certificate, openssl_cms_verify, the_original_validator_accepts,
    write_to_target, CHALLENGE, PIN,
};

const NIE_ECC: &str = "FNMT-NIE-ECC-X0000000T";
const NIE_RSA: &str = "FNMT-NIE-RSA-X0000000T";
const A_REFERENCE_XML: &[u8] = include_bytes!("../../../testdata/reference/document.xml");

fn signed_by_the_nie(format: Format, data: &[u8], declared: &[(&str, &str)]) -> Vec<u8> {
    let certificate = certificate_labelled(NIE_ECC);
    a_cycle_signed_by(
        &certificate,
        PIN,
        format,
        ecdsa_composed_for_the_ec_certificate(&certificate),
        data,
        SignatureOperation::Sign,
        declared,
    )
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_cades_signature_made_with_the_ecc_nie_validates() {
    let signed = signed_by_the_nie(Format::Cades, CHALLENGE, &[("mode", "implicit")]);
    let signature = write_to_target("cades-nie-ecc.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_xades_signature_made_with_the_ecc_nie_validates() {
    let signed = signed_by_the_nie(
        Format::Xades(XadesVariant::Enveloping),
        A_REFERENCE_XML,
        &[],
    );

    the_original_validator_accepts(&write_to_target("xades-nie-ecc.xml", &signed));
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_pades_signature_made_with_the_ecc_nie_validates() {
    let signed = signed_by_the_nie(Format::Pades, &a_one_page_pdf(), &[]);

    the_original_validator_accepts(&write_to_target("pades-nie-ecc.pdf", &signed));
}

fn accepted_by(filter: &str, labels: &[&str]) -> Vec<usize> {
    let payload = labels
        .iter()
        .map(|label| {
            base64::engine::general_purpose::STANDARD.encode(certificate_labelled(label).der())
        })
        .collect::<Vec<_>>()
        .join(";");
    bridge()
        .filter_certificates(FilterRequest {
            filter_properties: filter,
            certificates_b64: &payload,
        })
        .expect("el motor tiene que contestar")
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_site_filter_on_the_serial_number_of_a_nie_lets_it_be_chosen_and_no_other() {
    let own = "filters=subject.rfc2254:(serialnumber=IDCES-X0000000T)\n";
    let someone_elses = "filters=subject.rfc2254:(serialnumber=IDCES-X9999999Z)\n";

    assert_eq!(accepted_by(own, &[NIE_ECC, NIE_RSA]), vec![0, 1]);
    assert!(accepted_by(someone_elses, &[NIE_ECC, NIE_RSA]).is_empty());
}
