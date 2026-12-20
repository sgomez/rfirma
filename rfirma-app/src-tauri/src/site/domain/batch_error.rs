//! Situaciones del lote remoto: alcance de los dos servlets y forma de su respuesta (ADR-0009).

use std::fmt;

/// Situación del fallo del lote remoto para su presentación en interfaz (ADR-0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    /// El servlet de prefirma no respondió.
    PresignerUnreachable,
    /// El servlet de postfirma no respondió.
    PostsignerUnreachable,
    /// La respuesta de prefirma no tiene la forma esperada.
    InvalidPresignResponse,
    /// La respuesta de postfirma no tiene la forma esperada.
    InvalidPostsignResponse,
    /// Uno de los dos servlets presenta un certificado TLS que el sistema no reconoce (ADR-0039).
    UntrustedServerCertificate,
}

/// Error del lote remoto con situación clasificada y detalle técnico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchError {
    situation: Situation,
    http_status: Option<u16>,
    server: Option<String>,
    detail: String,
}

impl BatchError {
    /// Crea un nuevo fallo con su situación y detalle técnico.
    pub fn new(situation: Situation, detail: impl Into<String>) -> Self {
        Self {
            situation,
            http_status: None,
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

    /// Crea el fallo de un servlet que contestó con un estado HTTP de error.
    pub fn answered(situation: Situation, http_status: u16, detail: impl Into<String>) -> Self {
        Self {
            http_status: Some(http_status),
            ..Self::new(situation, detail)
        }
    }

    /// Estado HTTP de error con que contestó el servlet, si llegó a contestar.
    pub fn http_status(&self) -> Option<u16> {
        self.http_status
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

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.situation, self.detail)
    }
}

impl std::error::Error for BatchError {}

#[cfg(test)]
mod tests;
