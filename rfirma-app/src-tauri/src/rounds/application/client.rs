//! Con qué cliente de Google se presenta rFirma: el propio de quien organiza, si ha puesto uno, o el que lleva esta compilación.

use std::sync::{Arc, Mutex};

use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::lock;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::GoogleClient;
use crate::rounds::ports::{KeptSecret, OwnClientMemory};

/// Los dos clientes posibles y dónde se recuerda el propio.
pub struct Clients {
    built_in: Option<GoogleClient>,
    memory: Arc<dyn OwnClientMemory + Send + Sync>,
    secret: Box<dyn KeptSecret + Send + Sync>,
    until_exit: Mutex<Option<GoogleClient>>,
}

impl Clients {
    /// El de la compilación, si lo lleva, y donde se recuerda el propio.
    pub fn with(
        built_in: Option<GoogleClient>,
        memory: Arc<dyn OwnClientMemory + Send + Sync>,
        secret: Box<dyn KeptSecret + Send + Sync>,
    ) -> Self {
        Self {
            built_in,
            memory,
            secret,
            until_exit: Mutex::default(),
        }
    }

    /// El que manda ahora; ninguno, si el propio está puesto y el llavero no da su secreto.
    pub fn in_use(&self) -> Option<GoogleClient> {
        if let Some(own) = lock(&self.until_exit).clone() {
            return Some(own);
        }
        let Some(id) = self.memory.own_client_id() else {
            return self.built_in.clone();
        };
        let secret = self.secret.read().ok().flatten()?;
        GoogleClient::with(&id, secret.expose_secret().unwrap_or_default())
    }

    /// El identificador del propio, si hay uno puesto.
    pub fn own_id(&self) -> Option<String> {
        let until_exit = lock(&self.until_exit)
            .as_ref()
            .map(|own| own.id().to_owned());
        until_exit.or_else(|| self.memory.own_client_id())
    }

    /// Pone el propio; sin llavero que guarde su secreto, dura lo que dura rFirma.
    pub fn put(&self, own: GoogleClient) -> Result<(), RoundError> {
        let secret = ProtectedSecret::from_str(own.secret());
        let kept = self.secret.save(&secret).is_ok();
        self.remember(kept.then(|| own.id()))?;
        *lock(&self.until_exit) = (!kept).then_some(own);
        Ok(())
    }

    /// Quita el propio.
    pub fn remove(&self) -> Result<(), RoundError> {
        self.remember(None)?;
        *lock(&self.until_exit) = None;
        // Sin identificador, un secreto que no se deje borrar no lo usa nadie.
        let _ = self.secret.forget();
        Ok(())
    }

    fn remember(&self, id: Option<&str>) -> Result<(), RoundError> {
        self.memory
            .remember_own_client_id(id)
            .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))
    }
}
