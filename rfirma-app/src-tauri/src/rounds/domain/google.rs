//! La autorización de Google para aplicaciones de escritorio: el cliente, lo que se pide en el navegador con PKCE y lo que vuelve de él.

use std::fmt;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::Value;
use url::Url;
use zeroize::Zeroizing;

use super::error::{RoundError, Situation};

/// El único permiso que se pide: los ficheros que crea rFirma.
const ONLY_OUR_FILES: &str = "https://www.googleapis.com/auth/drive.file";

/// Lo más que ocupa el fichero de un cliente.
pub const CLIENT_FILE_LIMIT: usize = 64 * 1024;

/// El cliente con el que rFirma se presenta a Google; su `Debug` no lo enseña.
#[derive(Clone, PartialEq, Eq)]
pub struct GoogleClient {
    id: String,
    secret: String,
}

impl GoogleClient {
    /// El de ese identificador y ese secreto, o ninguno si falta algo.
    pub fn with(id: &str, secret: &str) -> Option<Self> {
        let (id, secret) = (id.trim(), secret.trim());
        (!id.is_empty() && !secret.is_empty()).then(|| Self {
            id: id.to_owned(),
            secret: secret.to_owned(),
        })
    }

    /// El del fichero que descarga la consola de Google para una aplicación de escritorio; sus direcciones no se miran.
    pub fn in_downloaded_file(file: &[u8]) -> Result<Self, RoundError> {
        let invalid = |why: &str| RoundError::new(Situation::ClientFileInvalid, why);
        if file.len() > CLIENT_FILE_LIMIT {
            return Err(invalid("el fichero es demasiado grande"));
        }
        // El error de `serde` repite lo que lee, que puede ser el secreto.
        let content: Value =
            serde_json::from_slice(file).map_err(|_| invalid("el fichero no es JSON"))?;
        if content.get("web").is_some() {
            return Err(RoundError::new(
                Situation::ClientNotDesktop,
                "es el cliente de una aplicacion web",
            ));
        }
        let field = |name: &str| content["installed"][name].as_str().unwrap_or_default();
        Self::with(field("client_id"), field("client_secret"))
            .ok_or_else(|| invalid("faltan el identificador o el secreto de escritorio"))
    }

    /// El identificador.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// El secreto.
    pub fn secret(&self) -> &str {
        &self.secret
    }
}

impl fmt::Debug for GoogleClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GoogleClient(…)")
    }
}

/// Cómo está la sesión de Google de quien organiza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    /// No hay cliente con el que iniciarla.
    NoClient,
    /// No hay sesión.
    SignedOut,
    /// Iniciada y guardada en el llavero.
    SignedIn,
    /// Iniciada, pero sin llavero que la guarde.
    SignedInUntilExit,
}

/// Si entre los permisos concedidos, separados por espacios, está el de crear los ficheros de la ronda.
pub fn reaches_drive(scope: &str) -> bool {
    scope
        .split_whitespace()
        .any(|scope| scope == ONLY_OUR_FILES)
}

/// Lo que vuelve del navegador.
#[derive(Clone, PartialEq, Eq)]
pub enum Reply {
    /// La persona ha aceptado, y esto se cambia por los *tokens*.
    Granted(String),
    /// La persona ha dicho que no.
    Declined,
    /// Google no ha querido seguir.
    Refused,
}

/// Un inicio de sesión: su `state` y su verificador de PKCE, que no se repiten.
pub struct Authorization {
    state: String,
    verifier: Zeroizing<String>,
}

impl Authorization {
    /// Uno nuevo, o ninguno si el sistema no da aleatoriedad.
    pub fn generated() -> Result<Self, RoundError> {
        Ok(Self {
            state: random_text()?,
            verifier: Zeroizing::new(random_text()?),
        })
    }

    /// Con qué se demuestra que quien pidió el código es quien lo cambia.
    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    /// La dirección que se abre en el navegador, sobre la página de Google.
    pub fn url(&self, page: &str, client: &GoogleClient, back: &str) -> Result<String, RoundError> {
        let challenge = URL_SAFE_NO_PAD.encode(openssl::sha::sha256(self.verifier.as_bytes()));
        Url::parse_with_params(
            page,
            [
                ("client_id", client.id()),
                ("redirect_uri", back),
                ("response_type", "code"),
                ("scope", ONLY_OUR_FILES),
                ("state", &self.state),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("access_type", "offline"),
                ("prompt", "select_account"),
            ],
        )
        .map(String::from)
        .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))
    }

    /// Lo que dice una petición a la dirección de vuelta, o nada si no contesta a este inicio.
    pub fn reply_in(&self, target: &str) -> Option<Reply> {
        let (_, query) = target.split_once('?')?;
        let value = |name: &str| {
            url::form_urlencoded::parse(query.as_bytes())
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        if value("state")? != self.state {
            return None;
        }
        match value("error") {
            Some(error) if error == "access_denied" => Some(Reply::Declined),
            Some(_) => Some(Reply::Refused),
            None => value("code").map(Reply::Granted),
        }
    }
}

fn random_text() -> Result<String, RoundError> {
    let mut random = Zeroizing::new([0; 32]);
    getrandom::fill(random.as_mut())
        .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(random.as_ref()))
}
