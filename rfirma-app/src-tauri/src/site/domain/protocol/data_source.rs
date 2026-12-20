//! De dónde salen los datos cuando `dat` no los trae: el puerto que los baja y qué valor es una descarga.

/// El origen remoto de `dat`: quien baja lo que hay en una URL `http(s)` (`DataDownloader`, 1.9.2).
pub trait DataSource {
    /// Los bytes que hay en esa URL, o por qué no se han podido obtener.
    fn download(&self, url: &str) -> Result<Vec<u8>, DownloadError>;
}

/// Por qué no se pudo bajar el `dat`, para la presentación en interfaz (ADR-0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadSituation {
    /// El servidor presenta un certificado TLS que el sistema no reconoce (ADR-0039).
    UntrustedServerCertificate,
    /// Cualquier otra causa: no respondió, rechazó la petición o la respuesta no llegó entera.
    Failed,
}

/// Error de la descarga del `dat` con situación clasificada y detalle técnico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadError {
    situation: DownloadSituation,
    server: Option<String>,
    detail: String,
}

impl DownloadError {
    /// Una descarga que falló por una causa que no se distingue.
    pub fn failed(detail: impl Into<String>) -> Self {
        Self {
            situation: DownloadSituation::Failed,
            server: None,
            detail: detail.into(),
        }
    }

    /// Una descarga cuyo servidor `server` presenta un certificado TLS que no se reconoce.
    pub fn untrusted(server: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            situation: DownloadSituation::UntrustedServerCertificate,
            server: Some(server.into()),
            detail: detail.into(),
        }
    }

    /// Situación clasificada del error.
    pub fn situation(&self) -> DownloadSituation {
        self.situation
    }

    /// El servidor cuyo certificado no se reconoce, cuando la situación es esa.
    pub fn untrusted_server(&self) -> Option<&str> {
        self.server.as_deref()
    }

    /// Detalle técnico del error.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for DownloadError {}

const HTTP: &str = "http://";
const HTTPS: &str = "https://";

/// La URL de la que hay que bajar el `dat`, o nada si el valor son los datos en sí.
pub fn download_url(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    (trimmed.starts_with(HTTP) || trimmed.starts_with(HTTPS)).then_some(trimmed)
}

#[cfg(test)]
mod tests;
