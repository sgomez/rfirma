//! La traducción de los algoritmos que nombra la sede a los de rades.

use ::rades::{DigestAlgorithm, ObjectIdentifier, PolicyHashAlgorithm};

use super::admission::{POLICY_HASH_ALGORITHM, PRECALCULATED_HASH, TSA_DIGEST};
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::signing::domain::bridge::BridgeError;

pub(super) fn rades_algorithm(name: &str) -> Result<::rades::SignatureAlgorithm, BridgeError> {
    use ::rades::SignatureAlgorithm::{Ecdsa, RsaPkcs1v15, RsaPss};
    use DigestAlgorithm::{Sha1, Sha256, Sha384, Sha512};
    let not_supported = || BridgeError::NotSupported(name.to_owned());
    Ok(
        match SignatureAlgorithm::from_name(name).ok_or_else(not_supported)? {
            SignatureAlgorithm::Sha1Rsa => RsaPkcs1v15(Sha1),
            SignatureAlgorithm::Sha1Ecdsa => Ecdsa(Sha1),
            SignatureAlgorithm::Sha256Rsa => RsaPkcs1v15(Sha256),
            SignatureAlgorithm::Sha384Rsa => RsaPkcs1v15(Sha384),
            SignatureAlgorithm::Sha512Rsa => RsaPkcs1v15(Sha512),
            SignatureAlgorithm::Sha256RsaPss => RsaPss(Sha256),
            SignatureAlgorithm::Sha384RsaPss => RsaPss(Sha384),
            SignatureAlgorithm::Sha512RsaPss => RsaPss(Sha512),
            SignatureAlgorithm::Sha256Ecdsa => Ecdsa(Sha256),
            SignatureAlgorithm::Sha384Ecdsa => Ecdsa(Sha384),
            SignatureAlgorithm::Sha512Ecdsa => Ecdsa(Sha512),
        },
    )
}

/// El identificador de la huella en un CMS; `None` si es de las que la sede no puede pedir.
pub(super) fn digest_oid(digest: DigestAlgorithm) -> Option<ObjectIdentifier> {
    Some(ObjectIdentifier::new_unwrap(match digest {
        DigestAlgorithm::Sha1 => "1.3.14.3.2.26",
        DigestAlgorithm::Sha256 => "2.16.840.1.101.3.4.2.1",
        DigestAlgorithm::Sha384 => "2.16.840.1.101.3.4.2.2",
        DigestAlgorithm::Sha512 => "2.16.840.1.101.3.4.2.3",
        _ => return None,
    }))
}

pub(super) fn digest_algorithm(name: &str) -> Result<DigestAlgorithm, BridgeError> {
    match name.replace('-', "").to_ascii_uppercase().as_str() {
        "SHA1" => Ok(DigestAlgorithm::Sha1),
        "SHA256" => Ok(DigestAlgorithm::Sha256),
        "SHA384" => Ok(DigestAlgorithm::Sha384),
        "SHA512" => Ok(DigestAlgorithm::Sha512),
        _ => Err(BridgeError::NotSupported(format!(
            "{PRECALCULATED_HASH}={name}"
        ))),
    }
}

/// La huella de un sello, con los nombres, URI y OID que entiende AutoFirma; SHA-1 no vale nunca.
pub(super) fn stamp_digest_algorithm(name: &str) -> Result<DigestAlgorithm, BridgeError> {
    let normalized = name.to_ascii_uppercase().replace('-', "");
    let tail = normalized.rsplit('#').next().unwrap_or_default();
    match tail {
        "SHA256" | "2.16.840.1.101.3.4.2.1" => Ok(DigestAlgorithm::Sha256),
        "SHA384" | "2.16.840.1.101.3.4.2.2" => Ok(DigestAlgorithm::Sha384),
        "SHA512" | "2.16.840.1.101.3.4.2.3" => Ok(DigestAlgorithm::Sha512),
        "SHA3256" | "2.16.840.1.101.3.4.2.8" => Ok(DigestAlgorithm::Sha3_256),
        "SHA3384" | "2.16.840.1.101.3.4.2.9" => Ok(DigestAlgorithm::Sha3_384),
        "SHA3512" | "2.16.840.1.101.3.4.2.10" => Ok(DigestAlgorithm::Sha3_512),
        _ => Err(BridgeError::NotSupported(format!("{TSA_DIGEST}={name}"))),
    }
}

pub(super) fn policy_hash_algorithm(name: &str) -> Result<PolicyHashAlgorithm, BridgeError> {
    let normalized = name.to_ascii_lowercase().replace('-', "");
    let tail = normalized.rsplit(['#', '/']).next().unwrap_or_default();
    match tail {
        "sha1" => Ok(PolicyHashAlgorithm::Sha1),
        "sha256" => Ok(PolicyHashAlgorithm::Digest(DigestAlgorithm::Sha256)),
        "sha384" => Ok(PolicyHashAlgorithm::Digest(DigestAlgorithm::Sha384)),
        "sha512" => Ok(PolicyHashAlgorithm::Digest(DigestAlgorithm::Sha512)),
        _ => Err(BridgeError::NotSupported(format!(
            "{POLICY_HASH_ALGORITHM}={name}"
        ))),
    }
}
