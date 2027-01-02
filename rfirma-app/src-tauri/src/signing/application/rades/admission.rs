//! Qué claves de `extraParams` admite rades según el formato y la operación.

use std::collections::BTreeMap;

use crate::signing::domain::bridge::{BridgeError, Format, SignatureOperation};
use crate::site::domain::protocol::pairs_of;

pub(super) const MODE: &str = "mode";
pub(super) const ONLY_THE_SIGNER: &str = "includeOnlySignningCertificate";
pub(super) const PRECALCULATED_HASH: &str = "precalculatedHashAlgorithm";
pub(super) const CONTENT_TYPE_OID: &str = "contentTypeOid";
pub(super) const CONTENT_DESCRIPTION: &str = "contentDescription";
pub(super) const INCLUDE_MIME_TYPE: &str = "includeMimeTypeAttribute";
pub(super) const MIME_TYPE: &str = "mimeType";
pub(super) const EXP_POLICY: &str = "expPolicy";
pub(super) const POLICY_IDENTIFIER: &str = "policyIdentifier";
pub(super) const POLICY_HASH: &str = "policyIdentifierHash";
pub(super) const POLICY_HASH_ALGORITHM: &str = "policyIdentifierHashAlgorithm";
pub(super) const POLICY_QUALIFIER: &str = "policyQualifier";
const ALWAYS_TRUE: [&str; 2] = ["signingCertificateV2", "includeSigningTimeAttribute"];
const PROTOCOL_ONLY: [&str; 3] = ["format", "headless", "mandatoryCertSelection"];
const CMS_KEYS: [&str; 2] = [MODE, ONLY_THE_SIGNER];
const CADES_KEYS: [&str; 10] = [
    EXP_POLICY,
    POLICY_IDENTIFIER,
    POLICY_HASH,
    POLICY_HASH_ALGORITHM,
    POLICY_QUALIFIER,
    PRECALCULATED_HASH,
    CONTENT_TYPE_OID,
    CONTENT_DESCRIPTION,
    INCLUDE_MIME_TYPE,
    MIME_TYPE,
];

/// Las listas de claves que valen en un formato y una operación.
pub(super) struct AdmittedKeys(&'static [&'static [&'static str]]);

pub(super) fn keys_of(
    format: Format,
    operation: SignatureOperation,
) -> Result<AdmittedKeys, BridgeError> {
    match (format, operation) {
        (Format::Cms, SignatureOperation::Sign) => Ok(AdmittedKeys(&[&CMS_KEYS])),
        (Format::Cades, SignatureOperation::Sign) => Ok(AdmittedKeys(&[
            &CMS_KEYS,
            &CADES_KEYS,
            &PROTOCOL_ONLY,
            &ALWAYS_TRUE,
        ])),
        _ => Err(BridgeError::UnsupportedOperation(format, operation)),
    }
}

impl AdmittedKeys {
    pub(super) fn admit(
        &self,
        extra_params: &str,
    ) -> Result<BTreeMap<String, String>, BridgeError> {
        let parameters: BTreeMap<String, String> = pairs_of(extra_params).into_iter().collect();
        for (key, value) in &parameters {
            let key_str = key.as_str();
            if !self.0.iter().any(|keys| keys.contains(&key_str)) {
                return Err(BridgeError::NotSupported(key.clone()));
            }
            if ALWAYS_TRUE.contains(&key_str) && !value.eq_ignore_ascii_case("true") {
                return Err(BridgeError::NotSupported(format!("{key}={value}")));
            }
        }
        Ok(parameters)
    }
}
