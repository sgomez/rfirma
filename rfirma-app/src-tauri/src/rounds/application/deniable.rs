//! `DeniableSecret`, un secreto de Google que la persona puede negar: su negativa no se confunde con no tenerlo, y solo una acción suya se lo vuelve a pedir.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::identity::domain::keyring::KeyringError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::rounds::application::remembering::closed;
use crate::rounds::domain::error::RoundError;
use crate::rounds::ports::KeptSecret;

/// Un secreto guardado y si la última lectura acabó en negativa.
pub struct DeniableSecret {
    kept: Box<dyn KeptSecret + Send + Sync>,
    denied: AtomicBool,
}

impl DeniableSecret {
    /// El que guarda `kept`, sin leerlo todavía.
    pub fn of(kept: Box<dyn KeptSecret + Send + Sync>) -> Self {
        Self {
            kept,
            denied: AtomicBool::new(false),
        }
    }

    /// El guardado; un llavero que no contesta es como no tenerlo, y uno negado, un fallo.
    pub fn read(&self) -> Result<Option<ProtectedSecret>, RoundError> {
        let read = self.kept.read();
        let denied = matches!(read, Err(KeyringError::AccessDenied));
        self.denied.store(denied, Ordering::Relaxed);
        match read {
            Err(error) if denied => Err(closed(error)),
            read => Ok(read.ok().flatten()),
        }
    }

    /// Lo mismo, sin insistir a quien ya lo ha negado.
    pub fn read_without_insisting(&self) -> Option<ProtectedSecret> {
        if self.denied.load(Ordering::Relaxed) {
            return None;
        }
        self.read().ok().flatten()
    }

    /// Lo guarda, en lugar del que hubiera.
    pub fn save(&self, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        self.kept.save(secret)
    }

    /// Lo borra; no falla si ya no está.
    pub fn forget(&self) -> Result<(), KeyringError> {
        self.kept.forget()
    }
}
