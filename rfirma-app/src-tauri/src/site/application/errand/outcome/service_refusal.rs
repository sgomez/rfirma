//! El fallo de un servicio de la sede que se enseña antes de contestar: su certificado TLS no se reconoce (ADR-0039).

use crate::site::application::session::SiteRefusal;
use crate::site::domain::batch_error::BatchError;
use crate::site::domain::triphase_server::TriphaseServerError;

/// El fallo, según el cliente del servicio que lo dio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceRefusal {
    /// Uno de los dos servlets del lote remoto.
    Batch(BatchError),
    /// El servidor trifásico que la sede nombra en `serverUrl`.
    Triphase(TriphaseServerError),
}

impl ServiceRefusal {
    /// El rechazo que se enseña antes de contestarlo, o el mismo de vuelta si se contesta en el acto.
    pub fn shown_of(refusal: SiteRefusal) -> Result<Self, SiteRefusal> {
        match refusal {
            SiteRefusal::Batch(error) if error.untrusted_server().is_some() => {
                Ok(Self::Batch(error))
            }
            SiteRefusal::Triphase(error) if error.untrusted_server().is_some() => {
                Ok(Self::Triphase(error))
            }
            refusal => Err(refusal),
        }
    }

    /// El servidor cuyo certificado no se reconoce.
    pub fn server(&self) -> &str {
        match self {
            Self::Batch(error) => error.untrusted_server().unwrap_or_default(),
            Self::Triphase(error) => error.untrusted_server().unwrap_or_default(),
        }
    }

    /// El rechazo con que la sede recibe este fallo.
    pub fn refusal(&self) -> SiteRefusal {
        match self {
            Self::Batch(error) => SiteRefusal::Batch(error.clone()),
            Self::Triphase(error) => SiteRefusal::Triphase(error.clone()),
        }
    }
}
