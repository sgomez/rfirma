//! El servidor trifásico en memoria: contesta lo que se le dé, falla a petición y apunta cada formulario.

use std::sync::Mutex;

use super::UNTRUSTED_SERVLET;
use crate::site::domain::triphase_server::{Situation as TriphaseSituation, TriphaseServerError};
use crate::site::ports::TriphaseServer;

/// Una llamada que recibió el servidor trifásico en memoria: su URL y su formulario.
pub(crate) type ReceivedForm = (String, Vec<(&'static str, String)>);

/// Un servidor trifásico que contesta lo que se le dé a la prefirma y a la postfirma, y apunta cada formulario.
#[derive(Default)]
pub(crate) struct InMemoryTriphaseServer {
    presign: Vec<u8>,
    postsign: Vec<u8>,
    received: Mutex<Vec<ReceivedForm>>,
    failing: Option<FailingServer>,
}

/// Cómo falla el servidor trifásico en memoria.
#[derive(Clone, Copy)]
enum FailingServer {
    Unreachable,
    Untrusted,
}

impl InMemoryTriphaseServer {
    /// Un servidor con esas dos respuestas.
    pub(crate) fn answering(presign: &[u8], postsign: &[u8]) -> Self {
        Self {
            presign: presign.to_vec(),
            postsign: postsign.to_vec(),
            ..Self::default()
        }
    }

    /// Un servidor que nunca responde.
    pub(crate) fn unreachable() -> Self {
        Self {
            failing: Some(FailingServer::Unreachable),
            ..Self::default()
        }
    }

    /// Un servidor que presenta un certificado TLS que el sistema no reconoce.
    pub(crate) fn untrusted() -> Self {
        Self {
            failing: Some(FailingServer::Untrusted),
            ..Self::default()
        }
    }

    /// La URL y el formulario de cada llamada, en el orden en que llegaron.
    pub(crate) fn forms(&self) -> Vec<ReceivedForm> {
        crate::lock(&self.received).clone()
    }
}

impl TriphaseServer for InMemoryTriphaseServer {
    fn post(
        &self,
        server_url: &str,
        form: &[(&'static str, String)],
    ) -> Result<Vec<u8>, TriphaseServerError> {
        crate::lock(&self.received).push((server_url.to_owned(), form.to_vec()));
        match self.failing {
            Some(FailingServer::Unreachable) => {
                return Err(TriphaseServerError::new(
                    TriphaseSituation::ServerUnreachable,
                    "connection refused",
                ))
            }
            Some(FailingServer::Untrusted) => {
                return Err(TriphaseServerError::untrusted(
                    UNTRUSTED_SERVLET,
                    "certificate verify failed",
                ))
            }
            None => {}
        }
        let asked_for_the_presign = form
            .iter()
            .any(|(key, value)| *key == "op" && value == "pre");
        Ok(match asked_for_the_presign {
            true => self.presign.clone(),
            false => self.postsign.clone(),
        })
    }
}
