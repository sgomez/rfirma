//! Situaciones del servidor intermedio: cifrado, alcance del servlet y subida (ADR-0009).

use std::fmt;

/// Situación del fallo del servidor intermedio para su presentación en interfaz (ADR-0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    /// El descifrado o el cifrado del original no se pudo completar.
    DecryptionFailed,
    /// El servlet de almacenamiento o recuperación no respondió.
    ServletUnreachable,
    /// El servlet rechazó la subida de datos.
    UploadRejected,
    /// El servlet presenta un certificado TLS que el sistema no reconoce (ADR-0039).
    UntrustedServerCertificate,
}

/// Error del servidor intermedio con situación clasificada y detalle técnico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayError {
    situation: Situation,
    server: Option<String>,
    detail: String,
}

impl RelayError {
    /// Crea un nuevo fallo con su situación y detalle técnico.
    pub fn new(situation: Situation, detail: impl Into<String>) -> Self {
        Self {
            situation,
            server: None,
            detail: detail.into(),
        }
    }

    /// Crea el fallo de un servlet cuyo certificado TLS, el del servidor `server`, no se reconoce.
    pub fn untrusted(server: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            server: Some(server.into()),
            ..Self::new(Situation::UntrustedServerCertificate, detail)
        }
    }

    /// El servidor cuyo certificado no se reconoce, cuando la situación es esa.
    pub fn untrusted_server(&self) -> Option<&str> {
        self.server.as_deref()
    }

    /// Situación clasificada del error.
    pub fn situation(&self) -> Situation {
        self.situation
    }

    /// Detalle técnico del error.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.situation, self.detail)
    }
}

impl std::error::Error for RelayError {}

#[cfg(test)]
mod tests;
