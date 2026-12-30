//! `PendingMacosKeychain`, el llavero de macOS que aún no existe: sin Keychain Services falla como un Linux sin Secret Service (ADR-0035, ADR-0040).

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecrets;

/// El adaptador de `NamedSecrets` pendiente sobre el llavero de macOS.
pub struct PendingMacosKeychain;

impl PendingMacosKeychain {
    /// Siempre falla con `NoKeyring`, igual que un Linux sin Secret Service.
    pub fn new() -> Result<Self, KeyringError> {
        Err(KeyringError::NoKeyring)
    }
}

impl NamedSecrets for PendingMacosKeychain {
    fn read(&self, _entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        Err(KeyringError::NoKeyring)
    }

    fn save(&self, _entry: &KeyringEntry, _secret: &ProtectedSecret) -> Result<(), KeyringError> {
        Err(KeyringError::NoKeyring)
    }

    fn forget(&self, _entry: &KeyringEntry) -> Result<(), KeyringError> {
        Err(KeyringError::NoKeyring)
    }
}

#[cfg(test)]
mod tests;
