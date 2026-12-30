//! `RealKeyring`, los secretos de rFirma en el llavero del escritorio con `oo7` —portal de secretos o Secret Service—; solo en Linux (ADR-0034).

use std::collections::HashMap;
use std::future::Future;

use oo7::ashpd::desktop::ResponseError;

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecrets;

fn attributes_of(entry: &KeyringEntry) -> HashMap<&'static str, String> {
    HashMap::from([("purpose", format!("rfirma-{}", entry.name()))])
}

/// Lo que se lee en el gestor de contraseñas del escritorio.
fn label_of(entry: &KeyringEntry) -> String {
    if *entry == KeyringEntry::store_pin() {
        "Almacén de rFirma".to_owned()
    } else {
        format!("rFirma: {}", entry.name())
    }
}

/// Corre `future` en un hilo aparte, sobre el runtime global de Tauri, para no entrar en pánico
/// si ya hay uno activo ni cerrar la conexión de D-Bus que `oo7` deja abierta entre llamadas.
fn block_on<F>(future: F) -> F::Output
where
    F: Future + Send,
    F::Output: Send,
{
    std::thread::scope(|scope| {
        scope
            .spawn(|| tauri::async_runtime::handle().block_on(future))
            .join()
            .expect("el hilo del llavero no entra en pánico")
    })
}

fn classify(error: oo7::Error) -> KeyringError {
    match error {
        oo7::Error::File(oo7::file::Error::Portal(oo7::ashpd::Error::Response(response))) => {
            match response {
                ResponseError::Cancelled => KeyringError::AccessDenied,
                ResponseError::Other => KeyringError::KeyNotDelivered,
            }
        }
        oo7::Error::DBus(oo7::dbus::Error::Dismissed) => KeyringError::AccessDenied,
        _ => KeyringError::NoKeyring,
    }
}

/// El llavero del escritorio, alcanzado por el portal de secretos o Secret Service con `oo7`.
pub struct RealKeyring {
    backend: oo7::Keyring,
}

impl RealKeyring {
    /// Detecta el portal de secretos dentro del flatpak, o Secret Service por D-Bus fuera de él.
    pub fn new() -> Result<Self, KeyringError> {
        let backend = block_on(oo7::Keyring::new()).map_err(classify)?;
        Ok(Self { backend })
    }

    #[cfg(test)]
    fn from_backend(backend: oo7::Keyring) -> Self {
        Self { backend }
    }
}

impl NamedSecrets for RealKeyring {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        block_on(async {
            let items = self
                .backend
                .search_items(&attributes_of(entry))
                .await
                .map_err(classify)?;
            let Some(item) = items.first() else {
                return Ok(None);
            };
            let secret = item.secret().await.map_err(classify)?;
            Ok(Some(ProtectedSecret::new(secret.as_ref())))
        })
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        block_on(self.backend.create_item(
            &label_of(entry),
            &attributes_of(entry),
            secret.as_bytes(),
            true,
        ))
        .map_err(classify)
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        block_on(self.backend.delete(&attributes_of(entry))).map_err(classify)
    }
}

#[cfg(test)]
mod tests;
