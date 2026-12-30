//! El enlace de cada ronda en el llavero del escritorio, alcanzado bajo demanda; ningún otro sitio lo guarda (ADR-0010).

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecretsFactory;
use crate::rounds::domain::key::RoundLink;
use crate::rounds::domain::pasted::link_in;
use crate::rounds::ports::LinkKeeper;

/// Los enlaces en ese llavero.
pub struct KeyringLinks(pub NamedSecretsFactory);

fn entry_of(id: &str) -> KeyringEntry {
    KeyringEntry::named(format!("ronda-{id}"))
}

impl LinkKeeper for KeyringLinks {
    fn keep(&self, id: &str, link: &RoundLink) -> Result<(), KeyringError> {
        (self.0)()?.save(&entry_of(id), &ProtectedSecret::new(link.to_string()))
    }

    fn link(&self, id: &str) -> Result<Option<RoundLink>, KeyringError> {
        let kept = (self.0)()?.read(&entry_of(id))?;
        Ok(kept.and_then(|secret| link_in(secret.expose_secret().ok()?).ok()))
    }

    fn forget(&self, id: &str) -> Result<(), KeyringError> {
        (self.0)()?.forget(&entry_of(id))
    }
}
