//! La sesión de Google en el llavero del escritorio, como un secreto con nombre más (ADR-0034, ADR-0056).

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecretsFactory;
use crate::rounds::ports::SessionKeyring;

/// La sesión sobre el llavero que se alcanza así.
pub struct SessionInKeyring(pub NamedSecretsFactory);

fn entry() -> KeyringEntry {
    KeyringEntry::named("google-session")
}

impl SessionKeyring for SessionInKeyring {
    fn read(&self) -> Result<Option<ProtectedSecret>, KeyringError> {
        (self.0)()?.read(&entry())
    }

    fn save(&self, refresh: &ProtectedSecret) -> Result<(), KeyringError> {
        (self.0)()?.save(&entry(), refresh)
    }

    fn forget(&self) -> Result<(), KeyringError> {
        (self.0)()?.forget(&entry())
    }
}
