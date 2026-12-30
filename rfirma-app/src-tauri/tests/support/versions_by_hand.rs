//! Las versiones del documento escritas a mano, para probar una ronda sin el puente ni el token.

use rfirma_lib::rounds::domain::error::RoundError;
use rfirma_lib::rounds::ports::VersionReader;
use rfirma_lib::signing::domain::{DocumentSignature, DocumentSignatures, Validity};

/// Versiones de texto en las que cada línea `firma:<fecha>:<nombre>` es una firma y cualquier otra, un cambio a la vista.
pub struct ByHand;

fn signatures_in(version: &[u8]) -> Vec<DocumentSignature> {
    let text = String::from_utf8_lossy(version).into_owned();
    let mut signatures: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("firma:")?.split_once(':'))
        .map(|(date, name)| a_signature(date, name))
        .collect();
    signatures.sort_by(|one, other| one.signing_time.cmp(&other.signing_time));
    signatures
}

fn a_signature(date: &str, name: &str) -> DocumentSignature {
    DocumentSignature {
        name: name.to_owned(),
        id_number: String::new(),
        organization_identifier: None,
        organization_name: None,
        issuer: "AC".to_owned(),
        certificate_subject: String::new(),
        certificate_issuer: "CN=AC".to_owned(),
        certificate_serial_number: name.to_owned(),
        certificate_valid_from: None,
        certificate_valid_until: None,
        signature_algorithm: None,
        profile: None,
        signing_time: Some(date.to_owned()),
        validity: Validity::Valid,
        validity_reason: None,
        signing_date: None,
        closes_document: false,
        countersignatures: Vec::new(),
    }
}

impl VersionReader for ByHand {
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError> {
        Ok(DocumentSignatures::new(signatures_in(version), false))
    }

    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError> {
        let added = next.strip_prefix(previous).unwrap_or_default();
        let lines = String::from_utf8_lossy(added).lines().count();
        Ok(lines == 1 && added.starts_with(b"firma:"))
    }
}

/// Esa versión con una firma más.
pub fn signed_over(version: &[u8], date: &str, name: &str) -> Vec<u8> {
    [version, format!("firma:{date}:{name}\n").as_bytes()].concat()
}
