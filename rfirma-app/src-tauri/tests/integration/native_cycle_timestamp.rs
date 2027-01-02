//! Pruebas de integración del sello de tiempo de CAdES y XAdES contra una TSA de OpenSSL en el bucle local (ADR-0030).

use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation, XadesVariant};

use crate::support::fake_tsa::{unreachable_url, FakeTsa};
use crate::support::native_cycle::{
    a_cycle_of, a_cycle_that_may_fail, openssl_cms_verify, signing_certificate, write_to_target,
    CHALLENGE, PIN,
};

/// `id-aa-signatureTimeStampToken` (1.2.840.113549.1.9.16.2.14), codificado en DER.
const SIGNATURE_TIMESTAMP_OID: &[u8] = &[
    0x06, 0x0b, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x02, 0x0e,
];
const XADES_TIMESTAMP: &[u8] = b"SignatureTimeStamp>";
const REFERENCE_XML: &[u8] = b"<?xml version=\"1.0\"?><root><item>dato</item></root>";

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn a_signature_failure(format: Format, data: &[u8], tsa_url: &str) -> String {
    a_cycle_that_may_fail(
        &signing_certificate(),
        PIN,
        format,
        SignatureAlgorithm::Sha256Rsa,
        data,
        SignatureOperation::Sign,
        &[("tsaURL", tsa_url)],
    )
    .expect_err("una firma que no se puede sellar no debería salir")
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_cades_signature_that_asks_for_a_timestamp_carries_it_and_openssl_verifies_it() {
    let tsa = FakeTsa::start("fake-tsa-cades");

    let signed = a_cycle_of(
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        CHALLENGE,
        SignatureOperation::Sign,
        &[("mode", "implicit"), ("tsaURL", tsa.url())],
    );

    assert!(
        contains(&signed, SIGNATURE_TIMESTAMP_OID),
        "la firma CAdES no lleva el sello que se pidió"
    );
    let signature = write_to_target("cades-timestamped.p7s", &signed);
    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_xades_signature_that_asks_for_a_timestamp_carries_it() {
    let tsa = FakeTsa::start("fake-tsa-xades");

    let signed = a_cycle_of(
        Format::Xades(XadesVariant::Enveloping),
        SignatureAlgorithm::Sha256Rsa,
        REFERENCE_XML,
        SignatureOperation::Sign,
        &[("tsaURL", tsa.url())],
    );

    assert!(
        contains(&signed, XADES_TIMESTAMP),
        "la firma XAdES no lleva el sello que se pidió"
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_cades_signature_with_an_invalid_tsa_url_fails_instead_of_leaving_unstamped() {
    let failure = a_signature_failure(Format::Cades, CHALLENGE, "http://tsa invalida");

    assert!(
        failure.contains("TimestampFailedException"),
        "el fallo tiene que ser el del sello: {failure}"
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_xades_signature_whose_tsa_does_not_answer_fails_instead_of_leaving_unstamped() {
    let failure = a_signature_failure(
        Format::Xades(XadesVariant::Enveloping),
        REFERENCE_XML,
        &unreachable_url(),
    );

    assert!(
        failure.contains("TimestampFailedException"),
        "el fallo tiene que ser el del sello: {failure}"
    );
}
