//! `Dialogs`, los diálogos del llavero, que se apagan en todo el proceso al listar certificados: mientras, leer un secreto que necesita permiso falla sin preguntar.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use security_framework::base::Error;
use security_framework::os::macos::keychain::{KeychainUserInteractionLock, SecKeychain};

const AUTH_FAILED: i32 = -25293;
const INTERACTION_NOT_ALLOWED: i32 = -25308;

/// Los de este proceso.
pub static DIALOGS: Dialogs = Dialogs::new();

/// Cuándo han estado apagados.
pub struct Dialogs {
    off: RwLock<()>,
    times_off: AtomicU64,
}

/// Mientras vive, el llavero no pregunta nada.
pub struct DialogsOff<'a> {
    _no_prompt: KeychainUserInteractionLock,
    _off: RwLockReadGuard<'a, ()>,
}

impl Dialogs {
    const fn new() -> Self {
        Self {
            off: RwLock::new(()),
            times_off: AtomicU64::new(0),
        }
    }

    /// Los apaga hasta que se suelte lo que devuelve.
    pub fn turned_off(&self) -> Result<DialogsOff<'_>, Error> {
        let off = self.off.read().unwrap_or_else(PoisonError::into_inner);
        self.times_off.fetch_add(1, Ordering::SeqCst);
        Ok(DialogsOff {
            _no_prompt: SecKeychain::disable_user_interaction()?,
            _off: off,
        })
    }

    /// El `OSStatus` de `attempt`, repetido una vez si falló sin poder preguntar.
    pub fn able_to_ask(&self, mut attempt: impl FnMut() -> i32) -> i32 {
        let before = self.times_off_once_back_on();
        let status = attempt();
        let refused = matches!(status, AUTH_FAILED | INTERACTION_NOT_ALLOWED);
        if refused && self.times_off_once_back_on() != before {
            return attempt();
        }
        status
    }

    fn times_off_once_back_on(&self) -> u64 {
        let _on = self.off.write().unwrap_or_else(PoisonError::into_inner);
        self.times_off.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests;
