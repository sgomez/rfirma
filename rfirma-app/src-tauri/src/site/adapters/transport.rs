//! Transporte de producción para el servidor local HTTPS y WebSockets (ADR-0005, ADR-0017).

use crate::site::adapters::channel;
use crate::site::adapters::tls::{LocalCaStore, LocalServerCertificate};
use crate::site::domain::channel::{
    ChannelDuty, ChannelError, ChannelLocation, OpenChannel, Situation,
};
use crate::site::domain::local_ca::LocalCa;

use crate::site::application::errand::{Inbox, Transport};

/// Transporte WSS sobre la interfaz local con puerto sorteado.
pub struct LoopbackWss {
    store: LocalCaStore,
    inbox: Inbox,
}

impl LoopbackWss {
    /// Crea un transporte que emite su certificado con la CA local dada.
    pub fn new(store: LocalCaStore, inbox: Inbox) -> Self {
        Self { store, inbox }
    }
}

impl Transport for LoopbackWss {
    fn open(
        &self,
        location: &ChannelLocation,
        duty: ChannelDuty,
    ) -> Result<OpenChannel, ChannelError> {
        let unusable = |detail: String| ChannelError::new(Situation::MaterialNotUsable, detail);
        let ca = self
            .store
            .read()
            .map_err(|error| unusable(error.to_string()))?
            .ok_or_else(|| {
                unusable(
                    "no hay CA local con la que firmar el certificado del servidor local"
                        .to_owned(),
                )
            })?;
        let certificate =
            LocalServerCertificate::issued_by(&ca).map_err(|error| unusable(error.to_string()))?;

        channel::open(location, &certificate, duty, self.inbox.clone())
            .map_err(|error| told_apart_from_our_own(error, location, &ca))
    }
}

fn told_apart_from_our_own(
    error: ChannelError,
    location: &ChannelLocation,
    ca: &LocalCa,
) -> ChannelError {
    match location {
        ChannelLocation::Fixed(port)
            if error.situation() == Situation::NoDrawnPortIsFree
                && channel::occupant::is_another_instance(*port, ca) =>
        {
            ChannelError::new(Situation::ServedByAnotherInstance, error.detail())
        }
        _ => error,
    }
}

#[cfg(test)]
mod tests;
