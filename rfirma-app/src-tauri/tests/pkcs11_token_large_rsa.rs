//! Las claves RSA de 3072 y 4096 bits del token firman con cada resumen y OpenSSL las verifica (ADR-0014).

#[allow(dead_code)]
#[path = "pkcs11_token/support.rs"]
mod support;

use openssl::hash::MessageDigest;
use openssl::rsa::Padding;
use rfirma_lib::identity::adapters::pkcs11;
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;

use support::{openssl_verifies_for, reference, PIN, PRESIGN};

/// Cada clave RSA grande del token con el largo en bytes de su firma.
const LARGE_RSA: [(&str, usize); 2] =
    [("RSA-3072-AUTOFIRMADO", 384), ("RSA-4096-AUTOFIRMADO", 512)];

#[test]
fn each_digest_signs_with_the_large_rsa_keys_and_openssl_verifies_it_with_the_one_it_names() {
    for (label, signature_length) in LARGE_RSA {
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
                panic!("{label} con {} deberia firmar: {error}", algorithm.name())
            });

            assert_eq!(signature.len(), signature_length, "{label}");
            assert!(
                openssl_verifies_for(label, digest, Some(Padding::PKCS1), &signature),
                "{label} con {} no verifica con su propio resumen",
                algorithm.name()
            );
        }
    }
}
