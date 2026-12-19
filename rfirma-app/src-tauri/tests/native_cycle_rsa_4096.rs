//! Ciclo nativo CAdES, XAdES y PAdES con una clave RSA de 4096 bits, en el token y en el Almacén de rFirma (ADR-0001, ADR-0014).

#[path = "native_cycle/support.rs"]
mod support;

use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation, XadesVariant};

use support::{
    a_cycle_signed_by, a_one_page_pdf, a_self_signed_p12, an_installed_certificate_from,
    certificate_labelled, openssl_cms_verify, the_original_validator_accepts, write_to_target,
    CHALLENGE, INSTALLED_CERTIFICATE_PIN, PIN,
};

const RSA_4096: &str = "RSA-4096-PRUEBAS";
const A_REFERENCE_XML: &[u8] = include_bytes!("../../../testdata/reference/document.xml");

fn signed_by_the_token(format: Format, data: &[u8], declared: &[(&str, &str)]) -> Vec<u8> {
    a_cycle_signed_by(
        &certificate_labelled(RSA_4096),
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
fn a_cades_signature_made_with_the_4096_bit_key_validates() {
    let signed = signed_by_the_token(Format::Cades, CHALLENGE, &[("mode", "implicit")]);
    let signature = write_to_target("cades-rsa-4096.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_xades_signature_made_with_the_4096_bit_key_validates() {
    let signed = signed_by_the_token(
        Format::Xades(XadesVariant::Enveloping),
        A_REFERENCE_XML,
        &[],
    );

    the_original_validator_accepts(&write_to_target("xades-rsa-4096.xml", &signed));
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_pades_signature_made_with_the_4096_bit_key_validates() {
    let signed = signed_by_the_token(Format::Pades, &a_one_page_pdf(), &[]);

    the_original_validator_accepts(&write_to_target("pades-rsa-4096.pdf", &signed));
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so y libsoftokn3.so (just test-native)"]
fn a_4096_bit_p12_installed_in_the_rfirma_store_signs_with_the_keyring_secret() {
    let workdir = tempfile::tempdir().expect("directorio temporal");
    let p12 = a_self_signed_p12(workdir.path(), 4096, "1234");
    let installed = tempfile::tempdir().expect("directorio temporal");
    let certificate = an_installed_certificate_from(installed.path(), &p12, "1234");

    let signed = a_cycle_signed_by(
        &certificate,
        INSTALLED_CERTIFICATE_PIN,
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        CHALLENGE,
        SignatureOperation::Sign,
        &[("mode", "implicit")],
    );
    let signature = write_to_target("cades-rsa-4096-installed.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
}
