//! Puertos de la ronda de firmas: el acceso al Drive de quien organiza, lo que se hace en él con su cuenta y lo que se lee sin ninguna.

use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::RoundError;

/// La sesión de Google de quien organiza, vista desde la ronda.
pub trait DriveAccess {
    /// Un *token* que valga ahora, o `SessionNeeded`.
    fn access_token(&self) -> Result<AccessToken, RoundError>;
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
    /// Crea una carpeta privada.
    fn create_folder(&self, name: &str) -> Result<CreatedFolder, RoundError>;

    /// Deja leer la carpeta a quien tenga un enlace, sin cuenta.
    fn share_by_link(&self, folder: &str) -> Result<(), RoundError>;

    /// Crea un fichero en la carpeta y devuelve su identificador.
    fn create_file(&self, folder: &str, name: &str, content: &[u8]) -> Result<String, RoundError>;

    /// Una URL de un solo uso para escribir el fichero sin cuenta.
    fn upload_url(&self, file: &str) -> Result<String, RoundError>;

    /// Borra la carpeta con todo lo que hay dentro.
    fn delete(&self, folder: &str) -> Result<(), RoundError>;
}

/// Lo que cualquiera lee de una ronda, sin cuenta.
pub trait LinkReader {
    /// El contenido del fichero, tal como está en Drive.
    fn read(&self, file: &str) -> Result<Vec<u8>, RoundError>;
}
