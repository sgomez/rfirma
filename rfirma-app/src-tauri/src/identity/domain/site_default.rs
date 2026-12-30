//! El certificado por defecto en las sedes tal como se guarda: sus coordenadas y la huella que lo distingue del de otra persona (ADR-0010).

use openssl::sha::sha256;
use serde::{Deserialize, Serialize};

use crate::identity::domain::certificate::{CertificateRef, TokenCertificate};

/// Lo que se guarda del certificado por defecto en las sedes, sin nada que nombre al titular (ADR-0010).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteDefaultCertificate {
    reference: CertificateRef,
    /// SHA-256 del DER, en hexadecimal.
    fingerprint: String,
}

impl SiteDefaultCertificate {
    /// Lo que se guarda de `certificate`.
    pub fn of(certificate: &TokenCertificate) -> Self {
        Self {
            reference: certificate.reference().clone().without_its_label(),
            fingerprint: fingerprint_of(certificate),
        }
    }

    /// Sus coordenadas, que otro certificado puede compartir y pueden no llevar etiqueta.
    pub fn reference(&self) -> &CertificateRef {
        &self.reference
    }

    /// Si es `certificate`: las mismas coordenadas y el mismo contenido.
    pub fn matches(&self, certificate: &TokenCertificate) -> bool {
        self.reference.is_the_same_as(certificate.reference())
            && self.fingerprint == fingerprint_of(certificate)
    }
}

fn fingerprint_of(certificate: &TokenCertificate) -> String {
    sha256(certificate.der())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
