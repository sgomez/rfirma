//! `Dialogs`, los diálogos del llavero de macOS, que listar certificados apaga en todo el proceso: mientras, lo que necesite permiso falla sin preguntar.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use security_framework::base::Error;
use security_framework::os::macos::keychain::{KeychainUserInteractionLock, SecKeychain};

use super::macos_status::{AUTH_FAILED, INTERACTION_NOT_ALLOWED};

/// Los diálogos del llavero en este proceso.
pub static DIALOGS: Dialogs = Dialogs::new();

/// Si los diálogos están apagados y cuántas veces lo han estado.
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

    /// Ejecuta `attempt`, que falla con un `OSStatus`, y lo repite una vez si pudo fallar por estar apagados.
    pub fn run_retrying_if_turned_off<T>(
        &self,
        mut attempt: impl FnMut() -> Result<T, i32>,
    ) -> Result<T, i32> {
        let before = self.wait_until_on_and_count();
        let outcome = attempt();
        let refused = matches!(outcome, Err(AUTH_FAILED | INTERACTION_NOT_ALLOWED));
        if refused && self.wait_until_on_and_count() != before {
            return attempt();
        }
        outcome
    }

    fn wait_until_on_and_count(&self) -> u64 {
        let _on = self.off.write().unwrap_or_else(PoisonError::into_inner);
        self.times_off.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests;
