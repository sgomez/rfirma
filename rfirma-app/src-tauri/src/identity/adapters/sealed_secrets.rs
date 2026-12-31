//! `SealedSecrets`: los secretos con nombre en un solo fichero cifrado con `age`, cuya clave es lo único que va al llavero (ADR-0010, ADR-0040).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use age::pq::Identity;
use age::secrecy::ExposeSecret as _;
use zeroize::Zeroizing;

use crate::desktop::adapters::owner_file::OwnerFile;
use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::{NamedSecrets, NamedSecretsFactory};
use crate::lock;

/// Va en claro: una versión futura se reconoce aunque cambie el cifrado.
const MARK: &[u8] = b"rfirma-secrets ";
const FORMAT_VERSION: &[u8] = b"1";

type Secrets = BTreeMap<String, Zeroizing<Vec<u8>>>;

/// Los secretos de ese fichero, cifrados con una clave de ese llavero.
pub fn sealed_in(file: PathBuf, keyring: NamedSecretsFactory) -> NamedSecretsFactory {
    let sealed = Arc::new(SealedSecrets {
        file: OwnerFile::at(file),
        keyring,
        master: Mutex::default(),
        refusals: AtomicU64::new(0),
    });
    Arc::new(move || Ok(Box::new(sealed.clone())))
}

struct SealedSecrets {
    file: OwnerFile,
    keyring: NamedSecretsFactory,
    master: Mutex<Master>,
    refusals: AtomicU64,
}

/// La clave que abre el fichero, ya leída, o por qué no se pudo leer la última vez.
#[derive(Default)]
struct Master {
    key: Option<ProtectedSecret>,
    refusal: Option<KeyringError>,
}

/// El turno de una operación, con las negativas que había cuando se puso a la cola.
struct Turn<'a> {
    master: MutexGuard<'a, Master>,
    refusals: u64,
}

impl SealedSecrets {
    fn turn(&self) -> Turn<'_> {
        let refusals = self.refusals.load(Ordering::SeqCst);
        Turn {
            master: lock(&self.master),
            refusals,
        }
    }

    /// La clave del llavero; `None`, si contesta que no la tiene.
    fn key(&self, turn: &mut Turn<'_>) -> Result<Option<Identity>, KeyringError> {
        if turn.master.key.is_none() {
            turn.master.key = self.key_in_the_keyring(turn)?;
        }
        Ok(turn.master.key.as_ref().and_then(identity_in))
    }

    /// Quien esperaba mientras el llavero se negaba se queda con esa respuesta, sin preguntar otra vez.
    fn key_in_the_keyring(
        &self,
        turn: &mut Turn<'_>,
    ) -> Result<Option<ProtectedSecret>, KeyringError> {
        let refused_meanwhile = self.refusals.load(Ordering::SeqCst) != turn.refusals;
        if let Some(refusal) = turn.master.refusal.filter(|_| refused_meanwhile) {
            return Err(refusal);
        }
        (self.keyring)()
            .and_then(|keyring| keyring.read(&KeyringEntry::master_key()))
            .inspect_err(|refusal| {
                turn.master.refusal = Some(*refusal);
                self.refusals.fetch_add(1, Ordering::SeqCst);
            })
    }

    fn created_key(&self, turn: &mut Turn<'_>) -> Result<Identity, KeyringError> {
        let key = Identity::generate();
        let secret = ProtectedSecret::from_str(key.to_string().expose_secret());
        (self.keyring)()?.save(&KeyringEntry::master_key(), &secret)?;
        turn.master.key = Some(secret);
        Ok(key)
    }

    /// El cifrado que hay en el fichero; `None`, si no hay fichero o no es de rFirma.
    fn ciphertext(&self) -> Result<Option<Vec<u8>>, KeyringError> {
        let content = self.file.read().map_err(unreachable)?;
        let Some((version, sealed)) = content.as_deref().and_then(version_and_rest) else {
            return Ok(None);
        };
        if version != FORMAT_VERSION {
            return Err(KeyringError::NoKeyring);
        }
        Ok(Some(sealed.to_vec()))
    }

    /// Los secretos guardados; `None`, si no hay ninguno o se han perdido.
    fn secrets(&self, turn: &mut Turn<'_>) -> Result<Option<Secrets>, KeyringError> {
        let Some(ciphertext) = self.ciphertext()? else {
            return Ok(None);
        };
        let key = self.key(turn)?;
        Ok(key.and_then(|key| opened(&key, &ciphertext)))
    }

    fn write(&self, key: &Identity, secrets: &Secrets) -> Result<(), KeyringError> {
        let listed: BTreeMap<&str, &[u8]> = secrets
            .iter()
            .map(|(name, secret)| (name.as_str(), secret.as_slice()))
            .collect();
        let plain = Zeroizing::new(serde_json::to_vec(&listed).map_err(unreachable)?);
        let sealed = age::encrypt(&key.to_public(), &plain).map_err(unreachable)?;
        let content = [MARK, FORMAT_VERSION, b"\n", &sealed].concat();
        self.file.replace(&content).map_err(unreachable)
    }
}

impl NamedSecrets for Arc<SealedSecrets> {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        let secrets = self.secrets(&mut self.turn())?;
        Ok(secrets.and_then(|secrets| secrets.get(entry.name()).map(ProtectedSecret::new)))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let mut turn = self.turn();
        // Un fichero futuro o un llavero negado se saben antes de hacer esperar a otro proceso.
        self.ciphertext()?;
        self.key(&mut turn)?;
        let _alone = self.file.turn_to_write().map_err(unreachable)?;
        let ciphertext = self.ciphertext()?;
        let key = match self.key(&mut turn)? {
            Some(key) => key,
            None => self.created_key(&mut turn)?,
        };
        let mut secrets = ciphertext
            .and_then(|ciphertext| opened(&key, &ciphertext))
            .unwrap_or_default();
        let secret = Zeroizing::new(secret.as_bytes().to_vec());
        secrets.insert(entry.name().to_owned(), secret);
        self.write(&key, &secrets)
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        let mut turn = self.turn();
        if self.file.read().map_err(unreachable)?.is_none() {
            return Ok(());
        }
        self.secrets(&mut turn)?;
        let _alone = self.file.turn_to_write().map_err(unreachable)?;
        let mut secrets = self.secrets(&mut turn)?.unwrap_or_default();
        let was_there = secrets.remove(entry.name()).is_some();
        if secrets.is_empty() {
            return self.file.erase().map_err(unreachable);
        }
        match self.key(&mut turn)? {
            Some(key) if was_there => self.write(&key, &secrets),
            _ => Ok(()),
        }
    }
}

fn identity_in(key: &ProtectedSecret) -> Option<Identity> {
    key.expose_secret().ok()?.parse().ok()
}

fn version_and_rest(content: &[u8]) -> Option<(&[u8], &[u8])> {
    let marked = content.strip_prefix(MARK)?;
    let end = marked.iter().position(|byte| *byte == b'\n')?;
    let (version, rest) = (&marked[..end], &marked[end + 1..]);
    let is_a_number = !version.is_empty() && version.iter().all(u8::is_ascii_digit);
    is_a_number.then_some((version, rest))
}

fn opened(key: &Identity, ciphertext: &[u8]) -> Option<Secrets> {
    let plain = Zeroizing::new(age::decrypt(key, ciphertext).ok()?);
    let listed: BTreeMap<String, Vec<u8>> = serde_json::from_slice(&plain).ok()?;
    Some(
        listed
            .into_iter()
            .map(|(name, secret)| (name, Zeroizing::new(secret)))
            .collect(),
    )
}

/// Un fichero que no se deja leer ni escribir es como no tener llavero: los secretos duran lo que rFirma.
fn unreachable<E>(_: E) -> KeyringError {
    KeyringError::NoKeyring
}

#[cfg(test)]
mod tests;
