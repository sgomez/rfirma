//! `DeniableSecret`, un secreto de Google que la persona puede negar, y `KeyringRefusal`, la negativa que comparten todos los de la firma conjunta.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::identity::domain::keyring::KeyringError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::rounds::application::remembering::closed;
use crate::rounds::domain::error::RoundError;
use crate::rounds::ports::KeptSecret;

/// Si la persona ha negado el llavero: hasta que lo permita, solo lo que ella pida acude a él.
#[derive(Clone, Default)]
pub struct KeyringRefusal(Arc<AtomicBool>);

impl KeyringRefusal {
    /// Si sigue en pie.
    pub fn stands(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Lo que el llavero conteste la levanta, aunque sea que no tiene el secreto; que la persona lo niegue la pone.
    pub fn heed<T>(&self, answer: &Result<T, KeyringError>) {
        match answer {
            Ok(_) => self.0.store(false, Ordering::Relaxed),
            Err(KeyringError::AccessDenied) => self.0.store(true, Ordering::Relaxed),
            Err(_) => {}
        }
    }
}

/// Un secreto guardado y la negativa que puede recibir.
pub struct DeniableSecret {
    kept: Box<dyn KeptSecret + Send + Sync>,
    refusal: KeyringRefusal,
}

impl DeniableSecret {
    /// El que guarda `kept`, sin leerlo todavía.
    pub fn of(kept: Box<dyn KeptSecret + Send + Sync>, refusal: KeyringRefusal) -> Self {
        Self { kept, refusal }
    }

    /// El guardado; un llavero que no contesta es como no tenerlo, y uno negado, un fallo.
    pub fn read(&self) -> Result<Option<ProtectedSecret>, RoundError> {
        let read = self.kept.read();
        self.refusal.heed(&read);
        match read {
            Err(error @ KeyringError::AccessDenied) => Err(closed(error)),
            read => Ok(read.ok().flatten()),
        }
    }

    /// Lo mismo, sin insistir a quien ya lo ha negado.
    pub fn read_without_insisting(&self) -> Option<ProtectedSecret> {
        if self.refusal.stands() {
            return None;
        }
        self.read().ok().flatten()
    }

    /// Lo guarda, en lugar del que hubiera.
    pub fn save(&self, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let saved = self.kept.save(secret);
        self.refusal.heed(&saved);
        saved
    }

    /// Lo borra; no falla si ya no está.
    pub fn forget(&self) -> Result<(), KeyringError> {
        let forgotten = self.kept.forget();
        self.refusal.heed(&forgotten);
        forgotten
    }
}
