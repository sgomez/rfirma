//! Firma por PKCS#11 con las claves RSA de 3072 y 4096 bits del token `rfirma-test-rsa-large` (ADR-0014).

#[path = "pkcs11_token/support.rs"]
#[allow(dead_code, unused_imports)]
mod support;

use openssl::hash::MessageDigest;
use rfirma_lib::identity::adapters::pkcs11;
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;

use support::{openssl_verifies_for, reference, PIN, PRESIGN};

const RSA_3072: &str = "RSA-3072-PRUEBAS";
const RSA_4096: &str = "RSA-4096-PRUEBAS";

#[test]
fn each_digest_signs_with_each_large_key_and_openssl_verifies_it_with_the_one_it_names() {
    for (label, bits) in [(RSA_3072, 3072), (RSA_4096, 4096)] {
        for (algorithm, digest) in [
            (SignatureAlgorithm::Sha1Rsa, MessageDigest::sha1()),
            (SignatureAlgorithm::Sha256Rsa, MessageDigest::sha256()),
            (SignatureAlgorithm::Sha384Rsa, MessageDigest::sha384()),
            (SignatureAlgorithm::Sha512Rsa, MessageDigest::sha512()),
        ] {
            let signature = pkcs11::sign_with_secret(
                &reference(label),
                &ProtectedSecret::from_str(PIN),
                algorithm,
                PRESIGN,
            )
            .unwrap_or_else(|error| {
                panic!("{} con {label} deberia firmar: {error}", algorithm.name())
            });

            assert_eq!(
                signature.len(),
                bits / 8,
                "{} con {label}",
                algorithm.name()
            );
            assert!(
                openssl_verifies_for(label, digest, None, &signature),
                "{} con {label} no verifica con su propio resumen",
                algorithm.name()
            );
        }
    }
}

#[test]
fn a_large_key_signature_does_not_verify_under_a_digest_that_is_not_its_own() {
    let signature = pkcs11::sign_with_secret(
        &reference(RSA_4096),
        &ProtectedSecret::from_str(PIN),
        SignatureAlgorithm::Sha384Rsa,
        PRESIGN,
    )
    .expect("SHA384withRSA deberia firmar");

    assert!(!openssl_verifies_for(
        RSA_4096,
        MessageDigest::sha512(),
        None,
        &signature
    ));
}
