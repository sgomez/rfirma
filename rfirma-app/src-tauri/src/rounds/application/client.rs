//! Con qué cliente de Google se presenta rFirma: el propio de quien organiza, si ha puesto uno, o el que lleva esta compilación.

use std::sync::{Arc, Mutex};

use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::lock;
use crate::rounds::application::deniable::{DeniableSecret, KeyringRefusal};
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::GoogleClient;
use crate::rounds::ports::{KeptSecret, OwnClientMemory};

/// Los dos clientes posibles y dónde se recuerda el propio.
pub struct Clients {
    built_in: Option<GoogleClient>,
    memory: Arc<dyn OwnClientMemory + Send + Sync>,
    secret: DeniableSecret,
    refusal: KeyringRefusal,
    own: Mutex<Option<GoogleClient>>,
}

impl Clients {
    /// El de la compilación, si lo lleva, y donde se recuerda el propio.
    pub fn with(
        built_in: Option<GoogleClient>,
        memory: Arc<dyn OwnClientMemory + Send + Sync>,
        secret: Box<dyn KeptSecret + Send + Sync>,
    ) -> Self {
        let refusal = KeyringRefusal::default();
        Self {
            built_in,
            memory,
            secret: DeniableSecret::of(secret, refusal.clone()),
            refusal,
            own: Mutex::default(),
        }
    }

    /// La negativa que oye su secreto, para compartirla con los demás.
    pub fn refusal(&self) -> KeyringRefusal {
        self.refusal.clone()
    }

    /// El que manda ahora; ninguno, si el propio está puesto y el llavero no tiene su secreto.
    pub fn in_use(&self) -> Result<Option<GoogleClient>, RoundError> {
        self.with_the_secret(|| self.secret.read())
    }

    /// El mismo, sin insistir a quien ya ha negado el llavero.
    pub fn in_use_without_insisting(&self) -> Option<GoogleClient> {
        self.with_the_secret(|| Ok(self.secret.read_without_insisting()))
            .ok()
            .flatten()
    }

    fn with_the_secret(
        &self,
        read: impl Fn() -> Result<Option<ProtectedSecret>, RoundError>,
    ) -> Result<Option<GoogleClient>, RoundError> {
        let mut own = lock(&self.own);
        if own.is_none() {
            let Some(id) = self.memory.own_client_id() else {
                return Ok(self.built_in.clone());
            };
            *own = read()?.and_then(|secret| {
                GoogleClient::with(&id, secret.expose_secret().unwrap_or_default())
            });
        }
        Ok(own.clone())
    }

    /// El identificador del propio, si hay uno puesto.
    pub fn own_id(&self) -> Option<String> {
        self.memory
            .own_client_id()
            .or_else(|| lock(&self.own).as_ref().map(|own| own.id().to_owned()))
    }

    /// Pone el propio; sin llavero que guarde su secreto, dura lo que dura rFirma.
    pub fn put(&self, own: GoogleClient) -> Result<(), RoundError> {
        let secret = ProtectedSecret::from_str(own.secret());
        let kept = self.secret.save(&secret).is_ok();
        self.remember(kept.then(|| own.id()))?;
        *lock(&self.own) = Some(own);
        Ok(())
    }

    /// Quita el propio.
    pub fn remove(&self) -> Result<(), RoundError> {
        self.remember(None)?;
        *lock(&self.own) = None;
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
