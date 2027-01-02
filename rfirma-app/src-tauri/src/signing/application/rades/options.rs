//! Los atributos que pide la sede, traducidos a las `Options` de CAdES de rades.

use std::collections::BTreeMap;

use ::rades::cades::{ContentHints, Options};
use ::rades::{
    CommitmentQualifier, CommitmentType, CommitmentTypeIndication, DigestAlgorithm, ExplicitPolicy,
    ObjectIdentifier, PolicyQualifier, SignerAttributesV2, SignerLocation,
};

use super::admission::{
    commitment_index, CITY, CLAIMED_ROLES, COMMITMENTS, COMMITMENT_IDENTIFIER, COMMITMENT_PREFIX,
    COMMITMENT_QUALIFIERS, CONTENT_DESCRIPTION, CONTENT_TYPE_OID, COUNTRY, EXP_POLICY,
    INCLUDE_MIME_TYPE, MIME_TYPE, POLICY_HASH, POLICY_HASH_ALGORITHM, POLICY_IDENTIFIER,
    POLICY_QUALIFIER, POSTAL_CODE,
};
use super::algorithm::policy_hash_algorithm;
use super::decoded;
use crate::signing::domain::bridge::BridgeError;

const OID_URN: &str = "urn:oid:";
const LIST_SEPARATOR: char = '|';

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
    if let Some(commitment) = commitment_of(parameters)? {
        options = options.commitment_type(commitment);
    }
    if let Some(roles) = claimed_roles_of(parameters)? {
        options = options.signer_attributes(SignerAttributesV2::claimed_roles(roles));
    }
    if let Some(location) = location_of(parameters) {
        options = options.signer_location(location);
    }
    Ok(options)
}

/// A lo sumo uno: las `Options` de rades solo guardan un compromiso.
fn commitment_of(
    parameters: &BTreeMap<String, String>,
) -> Result<Option<CommitmentTypeIndication>, BridgeError> {
    let declared = parameters.get(COMMITMENTS);
    let count = match declared {
        None => 0,
        Some(value) => value
            .parse::<usize>()
            .map_err(|_| BridgeError::NotSupported(format!("{COMMITMENTS}={value}")))?,
    };
    let stray = parameters.keys().find(|key| {
        commitment_index(key).is_some_and(|written| {
            !written
                .parse::<usize>()
                .is_ok_and(|index| index < count && index.to_string() == written)
        })
    });
    if let Some(key) = stray {
        return Err(BridgeError::NotSupported(key.clone()));
    }
    let mut commitments = Vec::new();
    for index in 0..count {
        commitments.push(commitment_at(parameters, index)?);
    }
    if commitments.len() > 1 {
        return Err(BridgeError::NotSupported(format!("{COMMITMENTS}={count}")));
    }
    Ok(commitments.pop())
}

fn commitment_at(
    parameters: &BTreeMap<String, String>,
    index: usize,
) -> Result<CommitmentTypeIndication, BridgeError> {
    let key = format!("{COMMITMENT_PREFIX}{index}{COMMITMENT_IDENTIFIER}");
    let identifier = parameters
        .get(&key)
        .ok_or_else(|| BridgeError::NotSupported(format!("{COMMITMENTS} sin {key}")))?;
    let commitment_type = match identifier.as_str() {
        "1" => CommitmentType::ProofOfOrigin,
        "2" => CommitmentType::ProofOfReceipt,
        "3" => CommitmentType::ProofOfDelivery,
        "4" => CommitmentType::ProofOfSender,
        "5" => CommitmentType::ProofOfApproval,
        "6" => CommitmentType::ProofOfCreation,
        _ => return Err(BridgeError::NotSupported(format!("{key}={identifier}"))),
    };
    let mut commitment = CommitmentTypeIndication::new(commitment_type);
    let key = format!("{COMMITMENT_PREFIX}{index}{COMMITMENT_QUALIFIERS}");
    let Some(qualifiers) = parameters.get(&key).filter(|value| !value.is_empty()) else {
        return Ok(commitment);
    };
    for qualifier in qualifiers.split(LIST_SEPARATOR) {
        let oid = ObjectIdentifier::new(qualifier)
            .map_err(|_| BridgeError::NotSupported(format!("{key}={qualifiers}")))?;
        commitment = commitment.qualifier(CommitmentQualifier::new(oid));
    }
    Ok(commitment)
}

fn claimed_roles_of(
    parameters: &BTreeMap<String, String>,
) -> Result<Option<Vec<&str>>, BridgeError> {
    let Some(value) = filled(parameters, CLAIMED_ROLES) else {
        return Ok(None);
    };
    let roles: Vec<&str> = value.split(LIST_SEPARATOR).collect();
    if roles.iter().any(|role| role.is_empty()) {
        return Err(BridgeError::NotSupported(format!(
            "{CLAIMED_ROLES}={value}"
        )));
    }
    Ok(Some(roles))
}

fn location_of(parameters: &BTreeMap<String, String>) -> Option<SignerLocation> {
    let city = filled(parameters, CITY);
    let country = filled(parameters, COUNTRY);
    let postal_code = filled(parameters, POSTAL_CODE);
    if city.is_none() && country.is_none() && postal_code.is_none() {
        return None;
    }
    let mut location = SignerLocation::new();
    if let Some(city) = city {
        location = location.locality(city);
    }
    if let Some(country) = country {
        location = location.country(country);
    }
    if let Some(postal_code) = postal_code {
        location = location.postal_address([postal_code]);
    }
    Some(location)
}

pub(super) fn filled<'a>(parameters: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    parameters
        .get(key)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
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
