//! El ciclo trifásico con una clave RSA de 4096 bits: CAdES, XAdES y PAdES se validan en el puente (ADR-0001, ADR-0014).

#[path = "native_cycle/support.rs"]
mod support;

use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation, XadesVariant};

use support::{
    a_cycle_signed_by, a_one_page_pdf, certificate_labelled, openssl_cms_verify,
    the_original_validator_accepts, write_to_target, CHALLENGE, LARGE_RSA, PIN,
};

const A_REFERENCE_XML: &[u8] = include_bytes!("../../../testdata/reference/document.xml");

fn signed_with_the_large_key(format: Format, data: &[u8], declared: &[(&str, &str)]) -> Vec<u8> {
    a_cycle_signed_by(
        &certificate_labelled(LARGE_RSA),
        PIN,
        format,
        SignatureAlgorithm::Sha256Rsa,
        data,
        SignatureOperation::Sign,
        declared,
    )
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_cades_signature_made_with_a_4096_bit_rsa_key_validates() {
    let signed = signed_with_the_large_key(Format::Cades, CHALLENGE, &[("mode", "implicit")]);
    let signature = write_to_target("cades-rsa-4096.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn an_enveloping_xades_signature_made_with_a_4096_bit_rsa_key_validates() {
    let signed = signed_with_the_large_key(
        Format::Xades(XadesVariant::Enveloping),
        A_REFERENCE_XML,
        &[],
    );

    the_original_validator_accepts(&write_to_target("xades-rsa-4096.xml", &signed));
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_pades_signature_made_with_a_4096_bit_rsa_key_validates() {
    let signed = signed_with_the_large_key(Format::Pades, &a_one_page_pdf(), &[]);

    the_original_validator_accepts(&write_to_target("pades-rsa-4096.pdf", &signed));
}
