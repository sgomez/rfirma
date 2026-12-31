//! Si un PDF admite iniciar una ronda y si la persona la organizaría firmando o sin firmar; cuenta lo que ocupa, pero el tamaño se comprueba al crearla.

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::holder::common_name_of;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::round::LARGEST_DOCUMENT;
use crate::signing::domain::{
    AdmissibleDocument, DocumentSignature, DocumentSignatures, SignatureStandard, Validity,
};

/// De quién se sabe que es una firma.
#[derive(Clone, Copy, Debug)]
pub struct Ownership<'a> {
    /// Los certificados de la persona que rFirma ve ahora.
    pub certificates: &'a [TokenCertificate],
    /// Si el documento lo acaba de firmar rFirma en esta sesión: su última firma es de la persona.
    pub just_signed: bool,
}

/// Cómo organizaría la persona la ronda de un PDF que se puede compartir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Organizer {
    /// Ya lo ha firmado, con ese nombre.
    Signing(String),
    /// No lo ha firmado.
    WithoutSigning,
}

/// Lo que se compartiría de un PDF que admite una ronda, quepa o no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sharing {
    /// Cómo la organizaría la persona.
    pub organizer: Organizer,
    /// Lo que ocupa el PDF, en bytes.
    pub bytes: usize,
    /// Lo que puede ocupar, en bytes.
    pub largest: usize,
}

impl Sharing {
    /// Ese PDF, organizado así.
    pub fn of(pdf: &[u8], organizer: Organizer) -> Self {
        Self {
            organizer,
            bytes: pdf.len(),
            largest: LARGEST_DOCUMENT,
        }
    }
}

/// El nombre con el que se crea la ronda, o nada si se pide sin firmar; nunca de otra forma que la pedida.
pub fn organizer_as_asked(
    organizer: Option<Organizer>,
    signing: bool,
) -> Result<Option<String>, RoundError> {
    match organizer {
        Some(Organizer::Signing(name)) if signing => Ok(Some(name)),
        Some(_) if !signing => Ok(None),
        _ => Err(RoundError::new(
            Situation::NotReadyToShare,
            "no se puede compartir de la forma pedida",
        )),
    }
}

/// Si la firma local admitiría otra firma en estos bytes, sin mirar las que ya hay.
pub fn admits_another_signature(pdf: &[u8]) -> bool {
    AdmissibleDocument::check(pdf).is_ok()
}

/// Cómo organizaría la persona la ronda de este documento, o nada si no se puede compartir.
pub fn organizer_of(
    signatures: &DocumentSignatures,
    ownership: Ownership<'_>,
) -> Option<Organizer> {
    let every_signature_holds = signatures
        .signatures()
        .iter()
        .all(|signature| signature.validity != Validity::Invalid);
    if signatures.format() != SignatureStandard::Pades
        || signatures.closed()
        || !every_signature_holds
    {
        return None;
    }
    let own = if ownership.just_signed {
        signatures.signatures().last()
    } else {
        signatures
            .signatures()
            .iter()
            .rfind(|signature| is_of_any(signature, ownership.certificates))
    };
    Some(own.map_or(Organizer::WithoutSigning, |signature| {
        Organizer::Signing(signature.name.clone())
    }))
}

fn is_of_any(signature: &DocumentSignature, certificates: &[TokenCertificate]) -> bool {
    certificates
        .iter()
        .any(|certificate| is_of(signature, certificate))
}

/// Si la firma es de ese certificado.
pub fn is_of(signature: &DocumentSignature, certificate: &TokenCertificate) -> bool {
    certificate.serial_number().as_deref() == Some(&signature.certificate_serial_number)
        && common_name_of(certificate.issuer().as_deref()) == signature.issuer
}

#[cfg(test)]
pub(super) mod tests;
