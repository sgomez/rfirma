//! Los atributos que pide la sede, traducidos a las `Options` de CAdES de rades.

use std::collections::BTreeMap;

use ::rades::cades::{ContentHints, Options};
use ::rades::{DigestAlgorithm, ExplicitPolicy, ObjectIdentifier, PolicyQualifier};

use super::admission::{
    CONTENT_DESCRIPTION, CONTENT_TYPE_OID, EXP_POLICY, INCLUDE_MIME_TYPE, MIME_TYPE, POLICY_HASH,
    POLICY_HASH_ALGORITHM, POLICY_IDENTIFIER, POLICY_QUALIFIER,
};
use super::algorithm::policy_hash_algorithm;
use super::decoded;
use crate::signing::domain::bridge::BridgeError;

const OID_URN: &str = "urn:oid:";

/// El permiso de SHA-1 se da ya decidido (ADR-0023), y solo si es la huella pedida.
pub(super) fn options_of(
    parameters: &BTreeMap<String, String>,
    digest: Option<DigestAlgorithm>,
) -> Result<Options, BridgeError> {
    let legacy = digest.filter(|digest| *digest == DigestAlgorithm::Sha1);
    let mut options = Options::default().legacy_digests(legacy);
    if let Some(policy) = policy_of(parameters)? {
        options = options.signature_policy(policy);
    }
    if let Some(oid) = parameters.get(CONTENT_TYPE_OID) {
        let content_type = ObjectIdentifier::new(oid)
            .map_err(|_| BridgeError::NotSupported(format!("{CONTENT_TYPE_OID}={oid}")))?;
        let description = parameters.get(CONTENT_DESCRIPTION).cloned();
        options = options.content_hints(ContentHints::new(description, content_type));
    }
    let wants_mime_type = parameters
        .get(INCLUDE_MIME_TYPE)
        .is_some_and(|value| value.eq_ignore_ascii_case("true"));
    if let Some(mime_type) = parameters.get(MIME_TYPE).filter(|_| wants_mime_type) {
        options = options.mime_type(mime_type);
    }
    Ok(options)
}

fn policy_of(parameters: &BTreeMap<String, String>) -> Result<Option<ExplicitPolicy>, BridgeError> {
    let Some(identifier) = parameters.get(POLICY_IDENTIFIER) else {
        if let Some(qualifier) = parameters.get(POLICY_QUALIFIER) {
            return Err(BridgeError::NotSupported(format!(
                "{POLICY_QUALIFIER}={qualifier} sin {POLICY_IDENTIFIER}"
            )));
        }
        return match parameters.get(EXP_POLICY).map(String::as_str) {
            None => Ok(None),
            Some("FirmaAGE" | "FirmaAGE19") => Ok(Some(ExplicitPolicy::age_v1_9())),
            Some(other) => Err(BridgeError::NotSupported(format!("{EXP_POLICY}={other}"))),
        };
    };
    let missing = |key: &str| BridgeError::NotSupported(format!("{POLICY_IDENTIFIER} sin {key}"));
    let oid = ObjectIdentifier::new(identifier.strip_prefix(OID_URN).unwrap_or(identifier))
        .map_err(|_| BridgeError::NotSupported(format!("{POLICY_IDENTIFIER}={identifier}")))?;
    let hash = parameters
        .get(POLICY_HASH)
        .ok_or_else(|| missing(POLICY_HASH))?;
    let algorithm = parameters
        .get(POLICY_HASH_ALGORITHM)
        .ok_or_else(|| missing(POLICY_HASH_ALGORITHM))?;
    let hash = decoded(hash, "el hash de la política")?;
    let mut policy = ExplicitPolicy::new(oid, policy_hash_algorithm(algorithm)?, hash);
    if let Some(url) = parameters.get(POLICY_QUALIFIER) {
        policy = policy.qualifier(PolicyQualifier::Spuri(url.clone()));
    }
    Ok(Some(policy))
}
