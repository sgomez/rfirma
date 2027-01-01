//! Puertos de la ronda de firmas: la sesión de Google, el Drive de quien organiza, lo que se lee y se escribe sin ella, dónde se recuerdan el cliente propio, las rondas y sus enlaces, y quién juzga las versiones del documento.

use std::time::Duration;

use crate::identity::domain::keyring::KeyringError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::memory_error::MemoryError;
use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::RoundError;
use crate::rounds::domain::google::{GoogleClient, Reply};
use crate::rounds::domain::invitation::WorkFile;
use crate::rounds::domain::key::RoundLink;
use crate::rounds::domain::remembered::RememberedRounds;
use crate::signing::domain::DocumentSignatures;

/// La sesión de Google de quien organiza, vista desde la ronda.
pub trait DriveAccess {
    /// Un *token* que valga ahora, o `SessionNeeded`.
    fn access_token(&self) -> Result<AccessToken, RoundError>;

    /// Drive ha rechazado el último *token*: el siguiente tiene que ser otro.
    fn token_was_rejected(&self) {}
}

/// Lo que Google da al aceptar o al renovar.
pub struct Grant {
    /// El *token* de acceso.
    pub access: AccessToken,
    /// Cuánto dura.
    pub lasts: Duration,
    /// El *refresh token*, si viene uno nuevo.
    pub refresh: Option<ProtectedSecret>,
    /// Los permisos concedidos, separados por espacios.
    pub scope: String,
}

/// El servidor de autorización de Google.
pub trait GoogleAuthorization {
    /// La página en la que la persona acepta.
    fn page(&self) -> &str;

    /// Cambia el código que ha vuelto del navegador por los *tokens*.
    fn redeem(
        &self,
        client: &GoogleClient,
        code: &str,
        verifier: &str,
        back: &str,
    ) -> Result<Grant, RoundError>;

    /// Un *token* de acceso nuevo, o `SessionNeeded` si la sesión ha dejado de valer.
    fn renew(&self, client: &GoogleClient, refresh: &ProtectedSecret) -> Result<Grant, RoundError>;

    /// Retira el permiso concedido.
    fn revoke(&self, refresh: &ProtectedSecret) -> Result<(), RoundError>;
}

/// Un secreto de Google que se guarda entre arranques.
pub trait KeptSecret {
    /// El guardado; `None`, si no hay ninguno.
    fn read(&self) -> Result<Option<ProtectedSecret>, KeyringError>;

    /// Lo guarda, en lugar del que hubiera.
    fn save(&self, refresh: &ProtectedSecret) -> Result<(), KeyringError>;

    /// Lo borra; no falla si ya no está.
    fn forget(&self) -> Result<(), KeyringError>;
}

/// Donde la configuración recuerda el cliente de Google propio de quien organiza.
pub trait OwnClientMemory {
    /// El identificador del cliente propio, si hay uno puesto.
    fn own_client_id(&self) -> Option<String>;

    /// Lo recuerda, o lo olvida con `None`.
    fn remember_own_client_id(&self, id: Option<&str>) -> Result<(), MemoryError>;
}

/// La dirección de este equipo a la que vuelve el navegador.
pub trait WayBack: Send + Sync {
    /// Esa dirección.
    fn address(&self) -> &str;

    /// Espera a la primera petición que `understood` reconoce; nada, si se cancela.
    fn wait(&self, understood: &dyn Fn(&str) -> Option<Reply>) -> Option<Reply>;

    /// Deja de esperar.
    fn cancel(&self);
}

/// Una carpeta recién creada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatedFolder {
    /// Su identificador.
    pub id: String,
    /// Cuándo, en segundos desde 1970 según el reloj de Google.
    pub at: u64,
}

/// El Drive de quien organiza, con su cuenta.
pub trait OrganizerDrive: Sync {
    /// La dirección de correo de la cuenta.
    fn account_email(&self) -> Result<String, RoundError>;

    /// Crea una carpeta privada.
    fn create_folder(&self, name: &str) -> Result<CreatedFolder, RoundError>;

    /// Deja leer la carpeta a quien tenga un enlace, sin cuenta.
    fn share_by_link(&self, folder: &str) -> Result<(), RoundError>;

    /// Crea un fichero en la carpeta y devuelve su identificador.
    fn create_file(&self, folder: &str, name: &str, content: &[u8]) -> Result<String, RoundError>;

    /// Como `create_file`, para lo que puede ser grande.
    fn create_large_file(
        &self,
        folder: &str,
        name: &str,
        content: &[u8],
    ) -> Result<String, RoundError>;

    /// Una URL de un solo uso para escribir el fichero sin cuenta.
    fn upload_url(&self, file: &str) -> Result<String, RoundError>;

    /// La carpeta en la que está el fichero; nada, si la cuenta no lo alcanza.
    fn folder_of(&self, file: &str) -> Result<Option<String>, RoundError>;

    /// Borra la carpeta con todo lo que hay dentro.
    fn delete(&self, folder: &str) -> Result<(), RoundError>;
}

/// Cómo está un fichero de trabajo, que se escribe una sola vez.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkFileState {
    /// Se puede escribir.
    Free,
    /// Sigue vacío y ya no se puede escribir.
    Burnt,
    /// Alguien ha dejado más de lo que cabe.
    TooLarge,
    /// Lo que se ha escrito, tal como está en Drive.
    Written(Vec<u8>),
}

/// Lo que cualquiera lee de una ronda, sin cuenta.
pub trait LinkReader {
    /// El contenido del fichero, tal como está en Drive, si no pasa de `at_most` bytes.
    fn read(&self, file: &str, at_most: usize) -> Result<Vec<u8>, RoundError>;

    /// Si Drive dice que ese fichero no existe; que no deje leerlo no cuenta.
    fn is_deleted(&self, file: &str) -> Result<bool, RoundError>;

    /// Cómo está ese fichero de trabajo, con no más de `at_most` bytes; no escribe nada.
    fn work_file(&self, file: &WorkFile, at_most: usize) -> Result<WorkFileState, RoundError>;

    /// La hora de Google según su última respuesta y lo que ha pasado desde ella, en segundos desde 1970.
    fn google_time(&self) -> u64;
}

/// Lo que cualquiera con el enlace escribe en una ronda, sin cuenta.
pub trait LinkWriter {
    /// Escribe un fichero de trabajo; no dice cómo ha ido, porque la respuesta de Drive no lo dice (ADR-0056).
    fn write(&self, file: &WorkFile, content: &[u8]);
}

/// Lo que se sabe de una versión del documento por sus firmas.
pub trait VersionReader {
    /// Las firmas que lleva.
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError>;

    /// Si `next` es `previous` con una firma más y nada más que se vea.
    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError>;
}

/// Las rondas de este equipo, recordadas entre sesiones y sin sus enlaces (ADR-0010).
pub trait RoundsMemory {
    /// Las que hay; ninguna, si no se pueden leer.
    fn rounds(&self) -> RememberedRounds;

    /// Aplica `touch` a las que hay y las guarda, sin que nadie más las cambie mientras tanto.
    fn update(&self, touch: &mut dyn FnMut(&mut RememberedRounds)) -> Result<(), MemoryError>;
}

/// El enlace de cada ronda recordada, por su huella (ADR-0010).
pub trait LinkKeeper {
    /// Guarda el enlace, en lugar del que hubiera.
    fn keep(&self, id: &str, link: &RoundLink) -> Result<(), KeyringError>;

    /// El enlace guardado; `None`, si el llavero responde y no lo tiene.
    fn link(&self, id: &str) -> Result<Option<RoundLink>, KeyringError>;

    /// Borra el enlace; no falla si ya no está.
    fn forget(&self, id: &str) -> Result<(), KeyringError>;
}
