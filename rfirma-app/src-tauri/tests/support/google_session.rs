//! Lo que comparten las pruebas de la sesión de Google: el llavero doblado, el navegador y crear una ronda con esa sesión.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rfirma_lib::identity::domain::keyring::{KeyringEntry, KeyringError};
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::identity::ports::{NamedSecrets, NamedSecretsFactory};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::google::SessionState;
use rfirma_lib::rounds::domain::round::{CreatedRound, NewRound};
use rfirma_lib::rounds::{GoogleSession, OpenRounds, RoundsRoot};

#[allow(dead_code)]
#[path = "round_memory.rs"]
mod round_memory;

use crate::fake_drive::FakeDrive;
use round_memory::nothing_remembered;

pub const GOODBYE: &str = "Ya puedes volver";

/// Un llavero en memoria que, si se le dice, no contesta.
#[derive(Clone, Default)]
pub struct Keyring {
    secrets: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    failing: Arc<Mutex<Option<KeyringError>>>,
    keeping: Arc<Mutex<Option<KeyringError>>>,
    hiding: Arc<Mutex<Option<KeyringError>>>,
    reads: Arc<Mutex<Vec<String>>>,
}

impl Keyring {
    pub fn failing_with(error: KeyringError) -> Self {
        let keyring = Self::default();
        keyring.starts_failing_with(error);
        keyring
    }

    pub fn starts_failing_with(&self, error: KeyringError) {
        *self.failing.lock().unwrap() = Some(error);
    }

    /// Lee y guarda, pero no borra.
    #[allow(dead_code)]
    pub fn refuses_to_forget(&self, error: KeyringError) {
        *self.keeping.lock().unwrap() = Some(error);
    }

    /// Guarda y borra, pero no deja leer; con `None`, vuelve a dejar.
    #[allow(dead_code)]
    pub fn refuses_to_read(&self, error: Option<KeyringError>) {
        *self.hiding.lock().unwrap() = error;
    }

    #[allow(dead_code)]
    pub fn times_read(&self, name: &str) -> usize {
        let reads = self.reads.lock().unwrap();
        reads.iter().filter(|read| *read == name).count()
    }

    pub fn factory(&self) -> NamedSecretsFactory {
        let keyring = self.clone();
        Arc::new(move || match *keyring.failing.lock().unwrap() {
            Some(error) => Err(error),
            None => Ok(Box::new(keyring.clone())),
        })
    }

    pub fn held(&self) -> Vec<String> {
        let secrets = self.secrets.lock().unwrap();
        secrets
            .values()
            .map(|secret| String::from_utf8_lossy(secret).into_owned())
            .collect()
    }
}

impl NamedSecrets for Keyring {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        self.reads.lock().unwrap().push(entry.name().to_owned());
        if let Some(error) = *self.hiding.lock().unwrap() {
            return Err(error);
        }
        let secrets = self.secrets.lock().unwrap();
        Ok(secrets.get(entry.name()).map(ProtectedSecret::new))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let mut secrets = self.secrets.lock().unwrap();
        secrets.insert(entry.name().to_owned(), secret.as_bytes().to_vec());
        Ok(())
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        if let Some(error) = *self.keeping.lock().unwrap() {
            return Err(error);
        }
        self.secrets.lock().unwrap().remove(entry.name());
        Ok(())
    }
}

/// El navegador: sigue la dirección hasta la página que se queda abierta.
pub fn visit(url: &str) -> std::thread::JoinHandle<String> {
    let url = url.to_owned();
    std::thread::spawn(move || {
        let page = reqwest::blocking::get(url).expect("el navegador llega");
        String::from_utf8_lossy(&page.bytes().expect("se lee")).into_owned()
    })
}

pub fn way_back_in(url: &str) -> String {
    let asked = url::Url::parse(url).expect("es una direccion");
    let mut fields = asked.query_pairs();
    let back = fields.find(|(name, _)| name == "redirect_uri");
    back.expect("dice adonde volver").1.into_owned()
}

pub fn sign_in(session: &GoogleSession) -> Result<SessionState, RoundError> {
    session.sign_in(GOODBYE, &|url| {
        visit(url);
        Ok(())
    })
}

pub fn create_with(
    session: &Arc<GoogleSession>,
    drive: &FakeDrive,
) -> Result<CreatedRound, RoundError> {
    let guests = ["Ana Ruiz".to_owned()];
    let round = NewRound::of(b"%PDF-1.7", "Contrato.pdf", "GIL LOPEZ MARTA", &guests)?;
    rounds_of(session, drive).create(&round, &|_| {})
}

pub fn rounds_of(session: &Arc<GoogleSession>, drive: &FakeDrive) -> RoundsRoot {
    RoundsRoot {
        access: session.clone(),
        drive: drive.service(),
        opened: OpenRounds::default(),
        remembered: nothing_remembered(),
    }
}

pub fn situation_of<T: std::fmt::Debug>(result: Result<T, RoundError>) -> Situation {
    result.expect_err("tiene que fallar").situation()
}
