//! Rechazos a la sede: el código del catálogo que sale al cable, el detalle crudo que no sale y cómo lo nombra la ventana (ADR-0009).

use std::fmt;

use super::codes::{Parameter, SafCode, WireAnswer};

/// Situación del rechazo para la presentación en interfaz (ADR-0009).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RefusalSituation {
    /// La sede pide añadir una página en blanco al documento.
    AppendedSignaturePage,
    /// Un criterio de filtro que no está en la lista blanca.
    UnsupportedFilter,
    /// La sede declara una versión del protocolo no soportada.
    UnsupportedProtocolVersion,
    /// La petición de firma no trae formato.
    MissingFormat,
    /// La sede nombra un almacén de certificados que rFirma no abre.
    UnsupportedKeyStore,
    /// Ya hay un trámite de sede en curso.
    ErrandInFlight,
    /// Otra aplicación ocupa todos los puertos que ofrece la sede.
    PortsTaken,
    /// La sede pide firmar con SHA-1 (ADR-0023).
    Sha1,
    /// La sede pide cofirmar o contrafirmar una factura electrónica.
    InvoiceMultisignature,
    /// La sede pide contrafirmar fuera de CAdES, CMS y XAdES.
    UnsupportedCountersignature,
    /// El servidor de donde la sede manda bajar el `dat` presenta un certificado TLS que el sistema no reconoce (ADR-0039).
    UntrustedServerCertificate,
    /// Un servlet del servidor intermedio que hace falta viene vacío.
    EmptyServlet,
    /// Cualquier otra situación no clasificada individualmente.
    #[default]
    Unknown,
}

/// Un rechazo: lo que va a la sede y el detalle que se queda aquí.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    code: SafCode,
    blame: Option<Parameter>,
    situation: RefusalSituation,
    found_while_processing: bool,
    server: Option<String>,
    detail: String,
}

impl Refusal {
    /// Un rechazo con su detalle técnico, sin traducir y sin salir al cable.
    pub fn new(code: SafCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            blame: None,
            situation: RefusalSituation::Unknown,
            found_while_processing: false,
            server: None,
            detail: detail.into(),
        }
    }

    /// Rechazo SAF_03 sin un parámetro concreto al que señalar.
    pub fn params(detail: impl Into<String>) -> Self {
        Self::new(SafCode::Params, detail)
    }

    /// Rechazo SAF_03 indicando el parámetro que la sede mandó mal.
    pub fn about(blame: Parameter, detail: impl Into<String>) -> Self {
        Self {
            code: SafCode::Params,
            blame: Some(blame),
            situation: RefusalSituation::Unknown,
            found_while_processing: false,
            server: None,
            detail: detail.into(),
        }
    }

    /// El mismo rechazo, señalando al parámetro que lo provocó.
    #[must_use = "devuelve el rechazo con su parámetro, no lo modifica en su sitio"]
    pub fn blaming(mut self, blame: Parameter) -> Self {
        self.blame = Some(blame);
        self
    }

    /// Clasifica el rechazo con su situación para la interfaz.
    #[must_use = "devuelve el rechazo clasificado, no lo modifica en su sitio"]
    pub fn because(mut self, situation: RefusalSituation) -> Self {
        self.situation = situation;
        self
    }

    /// El mismo rechazo, nacido al procesar la petición y no al analizarla.
    #[must_use = "devuelve el rechazo marcado, no lo modifica en su sitio"]
    pub fn found_while_processing(mut self) -> Self {
        self.found_while_processing = true;
        self
    }

    /// Qué situación es, para la ventana y nunca para el cable.
    pub fn situation(&self) -> RefusalSituation {
        self.situation
    }

    /// El código que la sede recibe.
    pub fn code(&self) -> SafCode {
        self.code
    }

    /// El parámetro que lo provocó, cuando el rechazo es de uno.
    pub fn blame(&self) -> Option<Parameter> {
        self.blame
    }

    /// Respuesta que sale al cable: código y frase con el parámetro si lo hay.
    pub fn answer(&self) -> WireAnswer {
        WireAnswer::Refused {
            code: self.code,
            blame: self.blame,
        }
    }

    /// El servidor cuyo certificado TLS no se reconoce, cuando el rechazo es por eso.
    pub fn untrusted_server(&self) -> Option<&str> {
        self.server.as_deref()
    }

    /// El rechazo de una descarga del `dat` cuyo servidor presenta un certificado que no se reconoce.
    pub fn untrusted_download(
        blame: Parameter,
        server: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            server: Some(server.into()),
            ..Self::about(blame, detail).because(RefusalSituation::UntrustedServerCertificate)
        }
    }

    /// El rechazo de un servicio del servidor intermedio cuyo certificado no se reconoce.
    pub fn untrusted_service(
        code: SafCode,
        server: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            server: Some(server.into()),
            ..Self::new(code, detail).because(RefusalSituation::UntrustedServerCertificate)
        }
    }

    /// El detalle técnico crudo.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Si se enseña antes de contestar: lo que el original enseña al analizar, y lo que rFirma no firma.
    pub fn is_shown_before_it_is_answered(&self) -> bool {
        let refused_to_sign = matches!(
            self.situation,
            RefusalSituation::InvoiceMultisignature | RefusalSituation::UnsupportedCountersignature
        );
        let shown_by_the_original = !self.found_while_processing
            && matches!(
                self.code,
                SafCode::Params | SafCode::UnsupportedOperation | SafCode::LocalAccessBlocked
            );
        refused_to_sign || self.is_untrusted_server_certificate() || shown_by_the_original
    }
}

impl Refusal {
    fn is_untrusted_server_certificate(&self) -> bool {
        self.situation == RefusalSituation::UntrustedServerCertificate
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests;
