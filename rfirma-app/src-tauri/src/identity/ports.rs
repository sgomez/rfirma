//! Puertos del contexto de identidad: el token, el vigilante de los lectores, el almacén de los `.p12` instalados, el certificado recordado, el diálogo que pide un secreto y el llavero (`NamedSecrets`), con el PIN del Almacén de rFirma (`Keyring`) (ADR-0001, ADR-0014, ADR-0034).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::{CertificateRef, ListedCertificate, TokenCertificate};
use crate::identity::domain::error::TokenError;
use crate::identity::domain::holder::PromptedHolder;
use crate::identity::domain::keyring::{generate_pin, KeyringEntry, KeyringError};
use crate::identity::domain::listed::{Listed, ListedSkipping};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::readers::{Listing, Reader, UnsupportedDnie};
use crate::identity::domain::secret::{PinWarning, SecretName, StoreSecret};
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::identity::domain::store::Store;
use crate::memory_error::MemoryError;
use crate::signing::domain::Language;

/// El token visto desde los casos de uso: lista, dice cómo pide el secreto, firma e importa un `.p12` (ADR-0001).
pub trait Token {
    /// Los certificados firmables de un almacén.
    fn list(&self, store: &Store) -> Result<Vec<TokenCertificate>, TokenError>;

    /// Todos los certificados de un almacén, también los que no firman: con ellos se completa una cadena.
    fn every_certificate(&self, store: &Store) -> Result<Vec<TokenCertificate>, TokenError>;

    /// Los certificados firmables de un almacén sin abrir la ranura de los lectores `skipped`, y si se ha saltado alguna; por defecto, ninguna.
    fn list_skipping(
        &self,
        store: &Store,
        _skipped: &[String],
    ) -> Result<ListedSkipping, TokenError> {
        Ok(ListedSkipping::of_every_slot(self.list(store)?))
    }

    /// Todos los certificados de un almacén, sin abrir la ranura de los lectores `skipped`; por defecto, todas.
    fn every_certificate_skipping(
        &self,
        store: &Store,
        _skipped: &[String],
    ) -> Result<Vec<TokenCertificate>, TokenError> {
        self.every_certificate(store)
    }

    /// Cuántos certificados propios tiene un almacén, si sabe contarlos sin leer ninguno; por defecto, no sabe.
    fn holders_without_reading(&self, _store: &Store) -> Option<Result<usize, TokenError>> {
        None
    }

    /// El DNIe que rdnie reconoce en un lector y no lee, si lo hay; por defecto, ninguno.
    fn unsupported_dnie(&self) -> Option<UnsupportedDnie> {
        None
    }

    /// Los certificados firmables de un almacén, autenticándose con `pin` (ADR-0034).
    fn list_authenticated(
        &self,
        store: &Store,
        pin: &ProtectedSecret,
    ) -> Result<Vec<TokenCertificate>, TokenError>;

    /// Cómo hay que pedirle el secreto al almacén del certificado.
    fn secret_of(&self, reference: &CertificateRef) -> Result<StoreSecret, TokenError>;

    /// Lo que la tarjeta del certificado dice de sus intentos; sin señales, el diálogo de siempre (ADR-0047).
    fn pin_warning(&self, _reference: &CertificateRef) -> Result<PinWarning, TokenError> {
        Ok(PinWarning::Quiet)
    }

    /// Comprueba que la ranura del certificado ofrece el mecanismo del algoritmo, sin pedir el secreto.
    fn offers(
        &self,
        reference: &CertificateRef,
        algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError>;

    /// Si el almacén del certificado acepta el secreto, sin firmar nada.
    fn accepts_the_secret(
        &self,
        reference: &CertificateRef,
        secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), TokenError>;

    /// Firma `data` con la clave privada que acompaña al certificado y el secreto protegido (ADR-0001).
    fn sign_with_secret(
        &self,
        reference: &CertificateRef,
        secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError>;

    /// Hasta `release_the_login`, las firmas del certificado comparten un solo login, y el primer fallo corta las que quedan (ADR-0047).
    fn hold_one_login(&self, _reference: &CertificateRef) {}

    /// Cierra el login que compartían las firmas del certificado.
    fn release_the_login(&self, _reference: &CertificateRef) {}

    /// Si instalar y quitar un `.p12` es cosa del sistema y no del Almacén de rFirma: sin carpeta, sin PIN del llavero.
    fn installs_in_the_system(&self) -> bool {
        false
    }

    /// Si `reference` es de un `.p12` que rFirma instaló en el sistema, según lo apuntado en `directory`.
    fn installed_in_the_system(&self, _directory: &Path, _reference: &CertificateRef) -> bool {
        false
    }

    /// Importa un `.p12` al Almacén de rFirma en ese directorio, cifrado con `pin`, y lo devuelve.
    fn import_pkcs12(
        &self,
        directory: &Path,
        pkcs12: &[u8],
        password: &str,
        pin: &ProtectedSecret,
    ) -> Result<Store, TokenError>;

    /// Borra del Almacén de rFirma en ese directorio el certificado y su clave, autenticándose con `pin`.
    fn remove_certificate(
        &self,
        directory: &Path,
        reference: &CertificateRef,
        pin: &ProtectedSecret,
    ) -> Result<(), TokenError>;

    /// Lo que responde cada almacén al listarlo: sus certificados o su error.
    fn list_each(&self, stores: &[Store]) -> Listed {
        let mut listed = Listed::default();
        for store in stores {
            listed.heard(store, self.list(store));
        }
        listed
    }

    /// Los certificados de todos los almacenes: falla solo si ninguno se ha podido abrir.
    fn list_across(&self, stores: &[Store]) -> Result<Vec<TokenCertificate>, TokenError> {
        self.list_each(stores).certificates()
    }
}

/// El vigilante de los lectores de tarjetas: dice cómo quedan tras cada cambio, y nada más (ADR-0048).
pub trait ReaderWatch: Send {
    /// Cómo están ahora la primera vez; después, espera a que llegue o se vaya un lector o una tarjeta. `None`, si ya no se puede vigilar.
    fn next_change(&mut self) -> Option<Vec<Reader>>;
}

/// Quien vuelve a listar para una ventana cuando cambian las tarjetas: la principal o la de sede (ADR-0048).
pub trait Relisting {
    /// La lista nueva, si la ventana enseña una que cambiar, y cómo ha acabado el listado de las tarjetas.
    fn relisted(&self) -> (Option<Vec<ListedCertificate>>, Listing);
}

/// La carpeta del Almacén de rFirma y el directorio desechable donde se prueba un `.p12`, con sus permisos (ADR-0011).
pub trait InstalledFolder {
    /// Crea la carpeta indicada: el Almacén o el directorio de prueba.
    fn make(&self, directory: &Path) -> Result<(), String>;

    /// Deja la ruta legible solo por su dueño.
    fn restrict_to_owner(&self, path: &Path);

    /// Borra el directorio de prueba y todo lo que hubiera dentro.
    fn remove(&self, directory: &Path) -> Result<(), String>;

    /// Borra un fichero suelto si existe; no falla si ya no está.
    fn remove_file(&self, path: &Path);

    /// Una ruta nueva y desechable donde probar un `.p12` sin tocar el Almacén de rFirma.
    fn staging_directory(&self) -> PathBuf;
}

/// Los dos certificados recordados entre sesiones: el de la última firma y el de por defecto en las sedes (ADR-0010).
pub trait CertificateMemory {
    /// El certificado recordado, si lo hay.
    fn remembered_certificate(&self) -> Option<CertificateRef>;

    /// Apunta el certificado con el que se acaba de firmar, según permitan los interruptores.
    fn remember_the_certificate(&self, reference: &CertificateRef) -> Result<(), MemoryError>;

    /// Olvida el certificado recordado.
    fn forget_the_certificate(&self) -> Result<(), MemoryError>;

    /// El certificado por defecto en las sedes, si la persona ha puesto uno.
    fn site_default_certificate(&self) -> Option<SiteDefaultCertificate>;

    /// Pone el certificado por defecto en las sedes, digan lo que digan los interruptores de actividad.
    fn remember_the_site_default(&self, certificate: &TokenCertificate) -> Result<(), MemoryError>;

    /// Quita el certificado por defecto en las sedes.
    fn forget_the_site_default(&self) -> Result<(), MemoryError>;
}

/// Los secretos de rFirma en el llavero del escritorio, cada uno con su nombre (ADR-0034).
pub trait NamedSecrets {
    /// El secreto guardado con ese nombre; `None`, si el llavero responde y no lo tiene.
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError>;

    /// Guarda el secreto con ese nombre, en lugar del que hubiera.
    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError>;

    /// Borra el secreto de ese nombre; no falla si ya no está.
    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError>;
}

/// El PIN del Almacén de rFirma en el llavero del escritorio (ADR-0034).
pub trait Keyring {
    /// El PIN si el llavero ya lo tiene, sin crear nada.
    fn pin(&self) -> Result<ProtectedSecret, KeyringError>;

    /// Genera un PIN nuevo y lo guarda en el llavero.
    fn create_pin(&self) -> Result<ProtectedSecret, KeyringError>;

    /// El PIN del almacén: lo crea si el llavero todavía no lo tiene.
    fn get_or_create_pin(&self) -> Result<ProtectedSecret, KeyringError> {
        match self.pin() {
            Err(KeyringError::PinMissing) => self.create_pin(),
            other => other,
        }
    }
}

impl<S: NamedSecrets + ?Sized> Keyring for S {
    fn pin(&self) -> Result<ProtectedSecret, KeyringError> {
        self.read(&KeyringEntry::store_pin())?
            .ok_or(KeyringError::PinMissing)
    }

    fn create_pin(&self) -> Result<ProtectedSecret, KeyringError> {
        let pin = generate_pin();
        self.save(&KeyringEntry::store_pin(), &pin)?;
        Ok(pin)
    }
}

/// Alcanza el llavero del escritorio bajo demanda: instalar y firmar lo invocan solo cuando hace falta, nunca al listar ni al elegir certificado (ADR-0034).
pub type KeyringFactory =
    Arc<dyn Fn() -> Result<Box<dyn Keyring + Send + Sync>, KeyringError> + Send + Sync>;

/// Alcanza los secretos con nombre del llavero bajo demanda, como `KeyringFactory` el PIN.
pub type NamedSecretsFactory =
    Arc<dyn Fn() -> Result<Box<dyn NamedSecrets + Send + Sync>, KeyringError> + Send + Sync>;

/// La ventana que pidió el secreto, sobre la que el diálogo se hace modal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginWindow {
    /// La ventana principal de la aplicación.
    Main,
    /// La ventana del trámite de sede.
    Site,
}

impl OriginWindow {
    /// La etiqueta con la que Tauri identifica esa ventana.
    pub fn label(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Site => "site",
        }
    }
}

/// Solicitud interactiva de credenciales (PIN o contraseña de almacén).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretPromptRequest {
    /// Cómo se llama el secreto que se pide.
    pub secret: SecretName,
    /// Titular del certificado para el que se pide el secreto, si el DER lo dice.
    pub holder: Option<PromptedHolder>,
    /// Idioma preferido para los textos del diálogo.
    pub language: Language,
    /// Indica si se trata de un reintento tras un secreto erróneo.
    pub incorrect_secret: bool,
    /// Lo que la tarjeta dice de sus intentos, leído justo antes de este diálogo (ADR-0047).
    pub pin_warning: PinWarning,
    /// La ventana que pidió el secreto, o su ausencia si no se conoce.
    pub origin_window: Option<OriginWindow>,
}

/// Fallo o interrupción en la solicitud interactiva de credenciales.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretPromptError {
    /// La persona usuaria canceló el diálogo o pulsó Escape.
    Cancelled,
    /// Fallo al desplegar la interfaz gráfica o error del prompter.
    Failed(String),
}

impl fmt::Display for SecretPromptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => write!(f, "solicitud de secreto cancelada por la persona usuaria"),
            Self::Failed(reason) => write!(f, "no se pudo pedir el secreto: {reason}"),
        }
    }
}

impl std::error::Error for SecretPromptError {}

/// Puerto de diálogo interactivo para la solicitud de credenciales seguras.
pub trait SecretPrompter: Send + Sync {
    /// Presenta el diálogo interactivo para solicitar el secreto al usuario.
    fn prompt_secret(
        &self,
        request: &SecretPromptRequest,
    ) -> Result<ProtectedSecret, SecretPromptError>;
}

/// Fallo al pedir el secreto hasta que se acepta: el diálogo mismo, o un intento sin remedio.
#[derive(Debug)]
pub enum PromptedError<E> {
    /// La solicitud interactiva del secreto fue cancelada o falló.
    Prompt(SecretPromptError),
    /// El intento o la lectura del aviso fallaron, y `rejected` dijo que no merecía la pena reintentarlo.
    Attempt(E),
}

/// Pide el secreto hasta que `attempt` lo acepta, releyendo antes de cada diálogo el aviso del PIN; sin intentos restantes no hay diálogo, y un secreto rechazado no se reenvía (ADR-0001, ADR-0047).
pub fn prompted_until_accepted<T, E: From<TokenError>>(
    prompter: &dyn SecretPrompter,
    mut request: SecretPromptRequest,
    mut warning: impl FnMut() -> Result<PinWarning, E>,
    mut attempt: impl FnMut(&ProtectedSecret) -> Result<T, E>,
    rejected: impl Fn(&E) -> bool,
) -> Result<(ProtectedSecret, T), PromptedError<E>> {
    loop {
        request.pin_warning = warning()
            .and_then(|read| read.unless_locked().map_err(E::from))
            .map_err(PromptedError::Attempt)?;
        let secret = prompter
            .prompt_secret(&request)
            .map_err(PromptedError::Prompt)?;
        match attempt(&secret) {
            Ok(done) => return Ok((secret, done)),
            Err(error) if rejected(&error) => {
                request.incorrect_secret = true;
            }
            Err(other) => return Err(PromptedError::Attempt(other)),
        }
    }
}

#[cfg(test)]
mod tests;
