//! Puertos del contexto de escritorio: el registro de manejadores, la memoria de la versión publicada, su instalador y lo que alcanza la línea de órdenes, ventana de `-certgui` incluida.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, Utc};

use crate::desktop::domain::command_line::WindowIntent;
use crate::desktop::domain::error::DesktopError;
use crate::desktop::domain::handlers::UrlHandler;
use crate::desktop::domain::installation::InstallFailure;
use crate::desktop::domain::sign_arguments::Algorithm;
use crate::desktop::domain::version_check::VersionCheck;
use crate::documents::domain::mass_signing::WriteRefusal;
use crate::identity::domain::certificate::{CertificateRef, TokenCertificate};
use crate::identity::domain::error::TokenError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::{PinWarning, SecretName};
use crate::identity::domain::store::StoreClass;
use crate::memory_error::MemoryError;
use crate::signing::domain::bridge::{BridgeError, Format, SignatureOperation};
use crate::signing::domain::DocumentSignatures;
use crate::site::domain::protocol::{DocumentType, SiteFilter};

/// Quién atiende un esquema según el escritorio, y cómo se elige (ADR-0015).
pub trait HandlerRegistry {
    /// Los manejadores registrados para el esquema, o nada si el sandbox no deja preguntar.
    fn registered_for(&self, scheme: &str) -> Option<Vec<UrlHandler>>;

    /// El manejador que la persona tiene elegido para el esquema, si eligió alguno.
    fn current_default_for(&self, scheme: &str) -> Option<String>;

    /// Deja ese manejador como elegido para el esquema.
    fn choose_for(&self, scheme: &str, handler: &str) -> Result<(), DesktopError>;

    /// Quita la clave del esquema, sin escribir ningún otro manejador en su lugar.
    fn remove_for(&self, scheme: &str) -> Result<(), DesktopError>;
}

/// La última comprobación de versión, recordada entre sesiones y exenta de los interruptores (ADR-0010).
pub trait VersionMemory {
    /// La última comprobación guardada, si la hay.
    fn last_version_check(&self) -> Option<VersionCheck>;

    /// Guarda la comprobación recién hecha.
    fn remember_version_check(&self, check: VersionCheck) -> Result<(), MemoryError>;
}

/// Descarga, verifica e instala la versión anunciada; fuera de Windows, no está disponible (ADR-0035).
pub trait UpdateInstaller {
    /// La versión que anuncia el feed de instalación, o nada si no hay una mayor.
    fn announced(&self) -> Result<Option<String>, InstallFailure>;

    /// Descarga la versión anunciada, verifica su firma, cierra la aplicación y ejecuta el instalador.
    fn install(&self) -> Result<(), InstallFailure>;
}

/// Entrega un fichero al proceso de escritorio, por la instancia única si ya está abierto.
pub trait DesktopHandover {
    /// Deja el fichero en la ventana de rFirma con su intención, sin esperar a que termine de abrirse.
    fn hand_over(&self, file: &Path, intent: WindowIntent) -> Result<(), String>;
}

/// Los almacenes de certificados que ve la línea de órdenes.
pub trait CertificateStores {
    /// Los certificados firmables de todos los almacenes, o por qué ninguno se ha podido abrir.
    fn certificates(&self) -> Result<Vec<TokenCertificate>, TokenError>;

    /// El módulo PKCS#11 ya descubierto que es, canonizada, la biblioteca que se nombra.
    fn discovered_module(&self, library: &str) -> Option<PathBuf>;

    /// La clase del almacén del que sale ese certificado, que la referencia sola no sabe si es el de rFirma.
    fn class_of(&self, reference: &CertificateRef) -> StoreClass {
        reference.store().class()
    }
}

/// El motor de filtros de la sede, aplicado a los certificados de la línea de órdenes.
pub trait CertificateFilter {
    /// Los certificados vigentes que cumplen el filtro, o por qué el motor no ha contestado.
    fn accepted(
        &self,
        filter: &SiteFilter,
        certificates: Vec<TokenCertificate>,
    ) -> Result<Vec<TokenCertificate>, String>;
}

/// El secreto que la orden pide en la terminal, y si es porque el anterior no valía.
pub struct AskedSecret<'a> {
    pub name: SecretName,
    pub alias: &'a str,
    pub incorrect: bool,
    pub warning: PinWarning,
}

/// La terminal desde la que se lanza la orden.
pub trait Terminal {
    /// Si hay una persona al otro lado que puede contestar a lo que se le pregunte.
    fn is_interactive(&self) -> bool;

    /// El secreto tecleado sin eco en la TTY, o por qué no se ha tecleado.
    fn secret(&self, asked: &AskedSecret<'_>) -> Result<ProtectedSecret, String>;

    /// La posición del certificado elegido en la lista, que empieza en `preselected`, o por qué no se ha elegido.
    fn chosen(&self, offered: &[OfferedCertificate], preselected: usize) -> Result<usize, String>;

    /// Deja la línea en stderr en el acto, sin esperar a que termine la orden.
    fn report(&self, line: &str);

    /// Desde aquí, el primer Ctrl-C se apunta en vez de matar el proceso, y el segundo lo mata en el acto.
    fn watch_for_interruptions(&self) {}

    /// Si ha llegado un Ctrl-C desde `watch_for_interruptions`.
    fn interrupted(&self) -> bool {
        false
    }
}

/// Un certificado como lo enseña la lista de `-certtui`: una fila aunque esté en varios almacenes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedCertificate {
    /// La entidad y su NIF si es de representante; el titular si es personal.
    pub headline: String,
    /// En calidad de qué firma: representante, con su nombre, o a título personal, con su DNI.
    pub capacity: String,
    pub issuer: String,
    pub expires: String,
    /// Los almacenes donde está, por orden de preferencia.
    pub stores: Vec<String>,
}

/// Los descriptores que abre quien lanza la orden, de donde sale el PIN de `-password-fd`.
pub trait SecretDescriptor {
    /// El secreto que hay en ese descriptor, o por qué no se ha podido leer.
    fn read(&self, descriptor: u32) -> Result<ProtectedSecret, String>;
}

/// Los ficheros que la orden lee y escribe.
pub trait CommandLineFiles {
    /// Los bytes del fichero, o por qué no se han podido leer.
    fn read(&self, path: &Path) -> Result<Vec<u8>, String>;

    /// Deja los bytes en esa ruta, sobrescribiendo lo que hubiera.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), String>;

    /// Deja los bytes en una ruta donde no hay nada, por un temporal de su carpeta que nunca se queda.
    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal>;

    /// Si la ruta es una carpeta.
    fn is_folder(&self, path: &Path) -> bool;

    /// Los ficheros de la carpeta y de sus subcarpetas, sin entrar en enlaces a carpetas.
    fn files_under(&self, folder: &Path) -> FolderWalk;

    /// La ruta canónica, o la misma ruta si no existe.
    fn canonical(&self, path: &Path) -> PathBuf;
}

/// Lo que deja recorrer una carpeta: sus ficheros y las carpetas que no se han podido leer, con el porqué.
#[derive(Debug, Default, PartialEq)]
pub struct FolderWalk {
    pub files: Vec<PathBuf>,
    pub unreadable: Vec<(PathBuf, String)>,
}

/// El validador del original, como lo usa su orden `verify`.
pub trait SignatureVerifier {
    /// Un texto por resultado de validez de las firmas del documento, con el validador de ese formato.
    fn results_of(&self, document: &[u8], format: Format) -> Result<Vec<String>, BridgeError>;
}

/// La lectura de las firmas de un documento, que la línea de órdenes pide al caso de uso de `signing` por su raíz.
pub trait SignatureReading {
    /// Las firmas del documento, en árbol con sus contrafirmas, o por qué no se han podido leer.
    fn signatures_in(&self, document: &[u8]) -> Result<DocumentSignatures, String>;
}

/// La zona horaria de quien lanza la orden.
pub trait LocalTimeZone {
    /// El desplazamiento de la hora local respecto de UTC en ese instante.
    fn offset_at(&self, instant: DateTime<Utc>) -> FixedOffset;
}

/// Lo que la orden pide firmar y con qué.
pub struct CommandLineSigning<'a> {
    pub input: &'a Path,
    pub certificate: &'a TokenCertificate,
    pub format: Format,
    pub operation: SignatureOperation,
    pub algorithm: Algorithm,
    pub terminal: &'a dyn Terminal,
    pub parameters: &'a BTreeMap<String, String>,
    pub document_length: usize,
    pub password_fd: Option<u32>,
    pub descriptor: &'a dyn SecretDescriptor,
    pub typed_in_the_window: Option<&'a ProtectedSecret>,
}

/// La firma por el camino de la sede, sin ventana ni AppHandle.
pub trait DocumentSigner {
    /// El documento firmado, o por qué no ha salido.
    fn sign(&self, request: &CommandLineSigning<'_>) -> Result<Vec<u8>, String>;

    /// Un documento de una Firma en lote, con el secreto de `secret`: se pide la primera vez que el token lo exige, una sola vez y sin reintento.
    fn sign_in_a_batch(
        &self,
        request: &CommandLineSigning<'_>,
        secret: &mut Option<ProtectedSecret>,
    ) -> Result<Vec<u8>, BatchSigningFailure>;

    /// Apunta el certificado con el que se acaba de firmar, si la memoria lo permite.
    fn remember(&self, certificate: &TokenCertificate);

    /// El certificado recordado, si la memoria guarda alguno.
    fn remembered(&self) -> Option<CertificateRef>;
}

/// Por qué no salió un documento de una Firma en lote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchSigningFailure {
    /// El certificado no abre sesión —el PIN no vale o no se ha podido pedir—, y con él no se ha firmado nada.
    Unopened(String),
    /// Ese documento, con su situación del ADR-0009 en camelCase.
    Document { situation: String, detail: String },
}

/// Por qué la ventana de `-certgui` no tiene ningún certificado que ofrecer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoCertificateToOffer {
    None,
    AllExpired { owned: usize },
    Excluded { owned: usize },
}

/// Lo que enseña la ventana de `-certgui`: los certificados que se pueden elegir, o por qué no hay ninguno.
pub enum WindowOffer<'a> {
    Certificates(&'a [TokenCertificate]),
    Nothing(NoCertificateToOffer),
}

/// El documento de `-i` que enseña la ventana de `-certgui`: dónde está, qué es según sus bytes y con qué formato se firma.
#[derive(Clone, Copy, Debug)]
pub struct WindowDocument<'a> {
    pub path: &'a Path,
    pub detected: DocumentType,
    pub format: Format,
}

/// Lo que devuelve la ventana de `-certgui`: el certificado y el PIN tecleado, la cancelación o por qué no se pudo elegir.
pub enum WindowChoice {
    Chosen {
        certificate: Box<TokenCertificate>,
        secret: Option<ProtectedSecret>,
    },
    Cancelled,
    Failed(String),
}

/// El elector gráfico: la ventana de sede con el origen «orden de terminal».
pub trait GraphicalPicker {
    /// Si hay un entorno gráfico en el que abrir la ventana.
    fn has_a_display(&self) -> bool;

    /// Lo que la persona elige en la ventana para firmar ese documento, o por qué no se ha abierto.
    fn chosen(
        &self,
        document: WindowDocument<'_>,
        offer: WindowOffer<'_>,
    ) -> Result<WindowChoice, String>;
}
