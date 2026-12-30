//! Los secretos de Google en el llavero del escritorio, cada uno como un secreto con nombre más (ADR-0034, ADR-0056).

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecretsFactory;
use crate::rounds::ports::KeptSecret;

/// Un secreto sobre el llavero que se alcanza así.
pub struct SecretInKeyring {
    secrets: NamedSecretsFactory,
    name: &'static str,
}

impl SecretInKeyring {
    /// El *refresh token* de la sesión de quien organiza.
    pub fn of_the_session(secrets: NamedSecretsFactory) -> Self {
        Self {
            secrets,
            name: "google-session",
        }
    }

    /// El secreto del cliente propio.
    pub fn of_the_own_client(secrets: NamedSecretsFactory) -> Self {
        Self {
            secrets,
            name: "google-client-secret",
        }
    }

    fn entry(&self) -> KeyringEntry {
        KeyringEntry::named(self.name)
    }
}

impl KeptSecret for SecretInKeyring {
    fn read(&self) -> Result<Option<ProtectedSecret>, KeyringError> {
        (self.secrets)()?.read(&self.entry())
    }

    fn save(&self, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        (self.secrets)()?.save(&self.entry(), secret)
    }

    fn forget(&self) -> Result<(), KeyringError> {
        (self.secrets)()?.forget(&self.entry())
    }
}
