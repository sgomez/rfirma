//! Lo que un equipo recuerda de sus rondas en las pruebas: su carpeta y un llavero en memoria que se puede quitar, negar o vaciar.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::{KeyringEntry, KeyringError};
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::identity::ports::{NamedSecrets, NamedSecretsFactory};
use rfirma_lib::rounds::Remembered;
use rfirma_lib::signing::adapters::memory::Memory;

/// Un llavero de escritorio en memoria.
#[derive(Clone, Default)]
pub struct FakeKeyring {
    kept: Arc<Mutex<BTreeMap<String, String>>>,
    failing: Arc<Mutex<Option<KeyringError>>>,
    asked: Arc<AtomicUsize>,
}

impl FakeKeyring {
    /// Un escritorio sin llavero.
    pub fn absent() -> Self {
        let keyring = Self::default();
        keyring.fail_with(Some(KeyringError::NoKeyring));
        keyring
    }

    /// Desde ahora contesta con ese fallo, o vuelve a ir.
    pub fn fail_with(&self, error: Option<KeyringError>) {
        *self.failing.lock().expect("nadie ha reventado") = error;
    }

    /// Los secretos guardados, con su nombre.
    pub fn kept(&self) -> BTreeMap<String, String> {
        self.kept.lock().expect("nadie ha reventado").clone()
    }

    /// Pierde todo lo que tenía.
    pub fn lose_everything(&self) {
        self.kept.lock().expect("nadie ha reventado").clear();
    }

    /// Cuántas veces se ha acudido a él.
    pub fn times_asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// La fábrica de secretos con nombre sobre él.
    pub fn factory(&self) -> NamedSecretsFactory {
        let keyring = self.clone();
        Arc::new(move || keyring.opened())
    }

    fn opened(&self) -> Result<Box<dyn NamedSecrets + Send + Sync>, KeyringError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match *self.failing.lock().expect("nadie ha reventado") {
            Some(error) => Err(error),
            None => Ok(Box::new(self.clone())),
        }
    }
}

impl NamedSecrets for FakeKeyring {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        let kept = self.kept();
        Ok(kept.get(entry.name()).map(ProtectedSecret::new))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let secret = secret.expose_secret().expect("es texto").to_owned();
        let mut kept = self.kept.lock().expect("nadie ha reventado");
        kept.insert(entry.name().to_owned(), secret);
        Ok(())
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        let mut kept = self.kept.lock().expect("nadie ha reventado");
        kept.remove(entry.name());
        Ok(())
    }
}

/// Las rondas del equipo cuya carpeta personal es esa.
pub fn remembered_in(home: &Path, keyring: &FakeKeyring) -> Remembered {
    rfirma_lib::rounds::remembered_in(Arc::new(Memory::at(&Paths::under(home))), keyring.factory())
}

/// Las de un equipo sin llavero, que no guarda ninguna.
pub fn nothing_remembered() -> Remembered {
    remembered_in(Path::new("/dev/null/rfirma"), &FakeKeyring::absent())
}
