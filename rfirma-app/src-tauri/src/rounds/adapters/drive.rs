//! Google Drive por HTTP: `AccountDrive`, con la cuenta de quien organiza, y `LinkDrive`, que lee sin cuenta y no conoce ningún *token*.

use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, DATE, LOCATION};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::ports::{CreatedFolder, LinkReader, OrganizerDrive};

const TIMEOUT: Duration = Duration::from_secs(120);

/// Cuántas veces se pide lo mismo mientras Drive diga que ahora no puede.
const ATTEMPTS: u32 = 6;

const FOLDER_TYPE: &str = "application/vnd.google-apps.folder";
const BINARY_TYPE: &str = "application/octet-stream";

/// Dónde está Drive y cómo se espera entre reintentos.
#[derive(Clone, Debug)]
pub struct DriveService {
    /// La raíz de la API.
    pub api: String,
    /// La página de la que se descarga sin cuenta.
    pub download: String,
    /// Cómo se espera.
    pub wait: fn(Duration),
}

impl DriveService {
    /// El de Google.
    pub fn of_google() -> Self {
        Self {
            api: "https://www.googleapis.com".to_owned(),
            download: "https://drive.google.com/uc".to_owned(),
            wait: std::thread::sleep,
        }
    }

    fn client() -> Result<Client, RoundError> {
        Client::builder()
            .timeout(TIMEOUT)
            .user_agent(concat!("rfirma/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| unreachable("preparar la conexion", error))
    }

    /// La respuesta buena a `request`, que se repite mientras Drive diga que ahora no puede.
    fn answer(
        &self,
        what: &str,
        request: impl Fn() -> RequestBuilder,
    ) -> Result<Response, RoundError> {
        let mut attempt = 0;
        loop {
            let response = request().send().map_err(|error| unreachable(what, error))?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            if !asks_to_come_back_later(response) {
                return Err(rejected(what, status));
            }
            attempt += 1;
            if attempt == ATTEMPTS {
                let detail = format!("{what}: {status} tras {ATTEMPTS} intentos");
                return Err(RoundError::new(Situation::Unreachable, detail));
            }
            (self.wait)(Duration::from_secs(1 << (attempt - 1)));
        }
    }
}

/// Un exceso de peticiones de Drive llega como 429 o como un 403 con ese motivo dentro.
fn asks_to_come_back_later(response: Response) -> bool {
    let status = response.status();
    status == StatusCode::TOO_MANY_REQUESTS
        || status.is_server_error()
        || (status == StatusCode::FORBIDDEN
            && response
                .text()
                .is_ok_and(|body| body.contains("ateLimitExceeded")))
}

fn rejected(what: &str, status: StatusCode) -> RoundError {
    let situation = match status {
        StatusCode::UNAUTHORIZED => Situation::SessionNeeded,
        _ => Situation::Refused,
    };
    RoundError::new(situation, format!("{what}: {status}"))
}

/// El error de `reqwest` sin la URL, que lleva identificadores de la ronda.
pub(super) fn unreachable(what: &str, error: reqwest::Error) -> RoundError {
    RoundError::new(
        Situation::Unreachable,
        format!("{what}: {}", error.without_url()),
    )
}

pub(super) fn unintelligible(what: &str) -> RoundError {
    RoundError::new(
        Situation::Refused,
        format!("{what}: la respuesta no se entiende"),
    )
}

/// El Drive de quien organiza, con su *token*.
pub struct AccountDrive {
    service: DriveService,
    client: Client,
    token: AccessToken,
}

impl AccountDrive {
    /// El Drive al que da acceso ese *token*.
    pub fn with(service: DriveService, token: AccessToken) -> Result<Self, RoundError> {
        Ok(Self {
            service,
            client: DriveService::client()?,
            token,
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}{path}", self.service.api))
            .header(AUTHORIZATION, format!("Bearer {}", self.token.as_str()))
    }

    fn json(&self, method: Method, path: &str, body: &Value) -> RequestBuilder {
        self.request(method, path)
            .header(CONTENT_TYPE, "application/json; charset=UTF-8")
            .body(body.to_string())
    }
}

impl OrganizerDrive for AccountDrive {
    fn create_folder(&self, name: &str) -> Result<CreatedFolder, RoundError> {
        let what = "crear la carpeta";
        let metadata = json!({ "name": name, "mimeType": FOLDER_TYPE });
        let response = self.service.answer(what, || {
            self.json(Method::POST, "/drive/v3/files", &metadata)
        })?;
        let at = google_time_of(&response).ok_or_else(|| unintelligible(what))?;
        let id = id_in(response).ok_or_else(|| unintelligible(what))?;
        Ok(CreatedFolder { id, at })
    }

    fn share_by_link(&self, folder: &str) -> Result<(), RoundError> {
        let anyone = json!({ "type": "anyone", "role": "reader" });
        let path = format!("/drive/v3/files/{folder}/permissions");
        self.service
            .answer("compartir por enlace", || {
                self.json(Method::POST, &path, &anyone)
            })
            .map(|_| ())
    }

    fn create_file(&self, folder: &str, name: &str, content: &[u8]) -> Result<String, RoundError> {
        let what = "crear un fichero";
        let boundary = boundary()?;
        let metadata = json!({ "name": name, "parents": [folder], "mimeType": BINARY_TYPE });
        let body = multipart(&boundary, &metadata, content);
        let response = self.service.answer(what, || {
            self.request(Method::POST, "/upload/drive/v3/files?uploadType=multipart")
                .header(
                    CONTENT_TYPE,
                    format!("multipart/related; boundary={boundary}"),
                )
                .body(body.clone())
        })?;
        id_in(response).ok_or_else(|| unintelligible(what))
    }

    fn upload_url(&self, file: &str) -> Result<String, RoundError> {
        let what = "pedir una URL de subida";
        let path = format!("/upload/drive/v3/files/{file}?uploadType=resumable");
        let response = self.service.answer(what, || {
            self.json(Method::PATCH, &path, &json!({}))
                .header("X-Upload-Content-Type", BINARY_TYPE)
        })?;
        response
            .headers()
            .get(LOCATION)
            .and_then(|url| url.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| unintelligible(what))
    }

    fn delete(&self, folder: &str) -> Result<(), RoundError> {
        let path = format!("/drive/v3/files/{folder}");
        self.service
            .answer("borrar la carpeta", || self.request(Method::DELETE, &path))
            .map(|_| ())
    }
}

fn google_time_of(response: &Response) -> Option<u64> {
    let date = response.headers().get(DATE)?.to_str().ok()?;
    let date = chrono::DateTime::parse_from_rfc2822(date).ok()?;
    date.timestamp().try_into().ok()
}

fn id_in(response: Response) -> Option<String> {
    let body: Value = serde_json::from_slice(&response.bytes().ok()?).ok()?;
    Some(body.get("id")?.as_str()?.to_owned())
}

fn boundary() -> Result<String, RoundError> {
    let random = || {
        getrandom::u64().map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))
    };
    Ok(format!("{:016x}{:016x}", random()?, random()?))
}

fn multipart(boundary: &str, metadata: &Value, content: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n\
         --{boundary}\r\nContent-Type: {BINARY_TYPE}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());
    body
}

/// Lo que se lee de Drive sin cuenta.
pub struct LinkDrive {
    service: DriveService,
    client: Client,
}

impl LinkDrive {
    /// El Drive tal como lo ve quien solo tiene el enlace.
    pub fn of(service: DriveService) -> Result<Self, RoundError> {
        Ok(Self {
            service,
            client: DriveService::client()?,
        })
    }
}

impl LinkReader for LinkDrive {
    fn read(&self, file: &str) -> Result<Vec<u8>, RoundError> {
        let what = "leer sin cuenta";
        let response = self.service.answer(what, || {
            self.client
                .get(&self.service.download)
                .query(&[("id", file), ("export", "download")])
        })?;
        if is_a_page(&response) {
            let detail = format!("{what}: Drive contesta una pagina");
            return Err(RoundError::new(Situation::Refused, detail));
        }
        let content = response.bytes().map_err(|error| unreachable(what, error))?;
        Ok(content.to_vec())
    }
}

/// En vez del fichero, la página de inicio de sesión o la de aviso.
fn is_a_page(response: &Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.starts_with("text/html"))
}

/// Corre `action` en un hilo aparte: `reqwest::blocking` no se puede usar dentro de tokio.
pub fn outside_the_runtime<T: Send>(action: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        scope
            .spawn(action)
            .join()
            .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
    })
}
