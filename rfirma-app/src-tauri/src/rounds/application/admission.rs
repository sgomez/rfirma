//! Si un PDF admite iniciar una ronda y con qué nombre la organizaría la persona; no mira el tamaño, que se comprueba al crearla.

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::holder::common_name_of;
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

/// Si la firma local admitiría otra firma en estos bytes, sin mirar las que ya hay.
pub fn admits_another_signature(pdf: &[u8]) -> bool {
    AdmissibleDocument::check(pdf).is_ok()
}

/// El nombre con el que la persona organizaría la ronda de este documento, o nada si no la puede iniciar.
pub fn organizer_of(signatures: &DocumentSignatures, ownership: Ownership<'_>) -> Option<String> {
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
    own.map(|signature| signature.name.clone())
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
