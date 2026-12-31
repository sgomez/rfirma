//! Google Drive por HTTP: `AccountDrive`, con la cuenta de quien organiza, y `LinkDrive`, que lee y escribe sin cuenta y no conoce ningún *token*.

use std::io::{Cursor, Read as _};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::blocking::{Body, Client, RequestBuilder, Response};
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, DATE, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

use super::patience::{longest_for, Clock, Timed, WITHOUT_MOVING};
use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::invitation::WorkFile;
use crate::rounds::domain::round::EMPTY_FILE;
use crate::rounds::ports::{CreatedFolder, LinkReader, LinkWriter, OrganizerDrive, WorkFileState};

/// Cuántas veces se pide lo mismo mientras Drive diga que ahora no puede.
const ATTEMPTS: u32 = 6;

/// Cuántas veces se vuelve a leer un fichero ya subido que Drive todavía enseña vacío.
const LATE_READS: u32 = 10;

const FOLDER_TYPE: &str = "application/vnd.google-apps.folder";
const BINARY_TYPE: &str = "application/octet-stream";

/// Dónde está Drive y cómo se espera.
#[derive(Clone)]
pub struct DriveService {
    /// La raíz de la API.
    pub api: String,
    /// La página de la que se descarga sin cuenta.
    pub download: String,
    /// Cómo se espera.
    pub wait: Arc<dyn Fn(Duration) + Send + Sync>,
    /// Cuánto ha pasado desde un instante cualquiera, siempre el mismo.
    pub now: Clock,
}

impl DriveService {
    /// El de Google.
    pub fn of_google() -> Self {
        let start = Instant::now();
        Self {
            api: "https://www.googleapis.com".to_owned(),
            download: "https://drive.google.com/uc".to_owned(),
            wait: Arc::new(std::thread::sleep),
            now: Arc::new(move || start.elapsed()),
        }
    }

    /// De dónde son las URL de subida que da.
    pub fn upload_origin(&self) -> &str {
        &self.api
    }

    fn client(redirects: Policy) -> Result<Client, RoundError> {
        Client::builder()
            .redirect(redirects)
            .timeout(WITHOUT_MOVING)
            .user_agent(concat!("rfirma/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| unreachable("preparar la conexion", error))
    }

    /// `request` con ese contenido, que se deja de mandar si tarda más de lo que le toca.
    fn uploading(&self, request: RequestBuilder, content: &Arc<[u8]>) -> RequestBuilder {
        let size = content.len() as u64;
        let content = Cursor::new(Arc::clone(content));
        let timed = Timed::of(content, Arc::clone(&self.now), (self.now)(), size);
        request
            .header(CONTENT_TYPE, BINARY_TYPE)
            .timeout(longest_for(size))
            .body(Body::sized(timed, size))
    }

    /// La respuesta buena a `request`, que se repite mientras Drive diga que ahora no puede.
    fn answer(
        &self,
        what: &str,
        request: impl Fn() -> RequestBuilder,
    ) -> Result<Response, RoundError> {
        self.answer_to_each(what, || Ok(request()))
    }

    /// Como `answer`, cuando preparar cada intento también puede fallar.
    fn answer_to_each(
        &self,
        what: &str,
        request: impl Fn() -> Result<RequestBuilder, RoundError>,
    ) -> Result<Response, RoundError> {
        self.answer_unless_missing(what, request)?
            .ok_or_else(|| rejected(what, StatusCode::NOT_FOUND))
    }

    /// Como `answer`, pero sin nada si lo pedido no existe.
    fn answer_unless_missing(
        &self,
        what: &str,
        request: impl Fn() -> Result<RequestBuilder, RoundError>,
    ) -> Result<Option<Response>, RoundError> {
        let mut attempt = 0;
        loop {
            let response = request()?
                .send()
                .map_err(|error| unreachable(what, error))?;
            let status = response.status();
            if status.is_success() {
                return Ok(Some(response));
            }
            if status == StatusCode::NOT_FOUND {
                return Ok(None);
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
            client: DriveService::client(Policy::default())?,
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

    /// La URL de subida que da Drive al anunciarle ese contenido.
    fn resumable(
        &self,
        what: &str,
        method: Method,
        path: &str,
        metadata: &Value,
    ) -> Result<String, RoundError> {
        let response = self.service.answer(what, || {
            self.json(method.clone(), path, metadata)
                .header("X-Upload-Content-Type", BINARY_TYPE)
        })?;
        response
            .headers()
            .get(LOCATION)
            .and_then(|url| url.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| unintelligible(what))
    }
}

impl OrganizerDrive for AccountDrive {
    fn account_email(&self) -> Result<String, RoundError> {
        let what = "preguntar de quien es la cuenta";
        let path = "/drive/v3/about?fields=user(emailAddress)";
        let response = self
            .service
            .answer(what, || self.request(Method::GET, path))?;
        response
            .text()
            .ok()
            .and_then(|body| serde_json::from_str::<Value>(&body).ok())
            .and_then(|about| about["user"]["emailAddress"].as_str().map(str::to_owned))
            .ok_or_else(|| unintelligible(what))
    }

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

    fn create_large_file(
        &self,
        folder: &str,
        name: &str,
        content: &[u8],
    ) -> Result<String, RoundError> {
        let what = "subir un fichero grande";
        let path = "/upload/drive/v3/files?uploadType=resumable";
        let metadata = json!({ "name": name, "parents": [folder], "mimeType": BINARY_TYPE });
        let content = Arc::from(content);
        let response = self.service.answer_to_each(what, || {
            let url = self.resumable(what, Method::POST, path, &metadata)?;
            Ok(self.service.uploading(self.client.put(url), &content))
        })?;
        id_in(response).ok_or_else(|| unintelligible(what))
    }

    fn upload_url(&self, file: &str) -> Result<String, RoundError> {
        let path = format!("/upload/drive/v3/files/{file}?uploadType=resumable");
        self.resumable("pedir una URL de subida", Method::PATCH, &path, &json!({}))
    }

    fn folder_of(&self, file: &str) -> Result<Option<String>, RoundError> {
        let what = "buscar la carpeta";
        let path = format!("/drive/v3/files/{file}?fields=parents");
        let found = self
            .service
            .answer_unless_missing(what, || Ok(self.request(Method::GET, &path)))?;
        found
            .map(|response| parent_in(response).ok_or_else(|| unintelligible(what)))
            .transpose()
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
    Some(body_of(response)?.get("id")?.as_str()?.to_owned())
}

fn parent_in(response: Response) -> Option<String> {
    let body = body_of(response)?;
    Some(body.get("parents")?.get(0)?.as_str()?.to_owned())
}

fn body_of(response: Response) -> Option<Value> {
    serde_json::from_slice(&response.bytes().ok()?).ok()
}

fn random() -> Result<u64, RoundError> {
    getrandom::u64().map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))
}

fn boundary() -> Result<String, RoundError> {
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
    /// Para las URL de subida, que nunca redirigen.
    uploads: Client,
    google_time: AtomicU64,
}

/// Lo que contesta una URL de subida cuando se le pregunta cuánto tiene.
enum UploadStatus {
    Open,
    Dead,
    /// Ya se ha subido, o ahora no lo sabe.
    Unsettled,
}

impl LinkDrive {
    /// El Drive tal como lo ve quien solo tiene el enlace.
    pub fn of(service: DriveService) -> Result<Self, RoundError> {
        Ok(Self {
            service,
            client: DriveService::client(Policy::default())?,
            uploads: DriveService::client(Policy::none())?,
            google_time: AtomicU64::new(0),
        })
    }

    /// El contenido, o nada si pasa de `at_most` bytes.
    fn content(&self, file: &str, at_most: usize) -> Result<Option<Vec<u8>>, RoundError> {
        let what = "leer sin cuenta";
        // Sin él, Drive puede contestar lo que había antes de la última escritura.
        let fresh = random()?.to_string();
        let since = (self.service.now)();
        let response = self.service.answer(what, || {
            self.client.get(&self.service.download).query(&[
                ("id", file),
                ("export", "download"),
                ("nocache", fresh.as_str()),
            ])
        })?;
        self.note_the_time_of(&response);
        if is_a_page(&response) {
            let detail = format!("{what}: Drive contesta una pagina");
            return Err(RoundError::new(Situation::Refused, detail));
        }
        let limit = at_most as u64 + 1;
        let size = response.content_length().unwrap_or(limit).min(limit);
        let mut content = Vec::new();
        Timed::of(response, Arc::clone(&self.service.now), since, size)
            .take(limit)
            .read_to_end(&mut content)
            .map_err(|error| {
                RoundError::new(Situation::Unreachable, format!("{what}: {}", error.kind()))
            })?;
        Ok((content.len() <= at_most).then_some(content))
    }

    fn upload_status(&self, url: &str) -> Result<UploadStatus, RoundError> {
        let response = self
            .uploads
            .put(url)
            .header(CONTENT_RANGE, "bytes */*")
            .header(CONTENT_LENGTH, 0)
            .send()
            .map_err(|error| unreachable("preguntar por una subida", error))?;
        self.note_the_time_of(&response);
        Ok(match response.status() {
            StatusCode::PERMANENT_REDIRECT => UploadStatus::Open,
            StatusCode::TOO_MANY_REQUESTS => UploadStatus::Unsettled,
            status if status.is_client_error() => UploadStatus::Dead,
            _ => UploadStatus::Unsettled,
        })
    }

    fn note_the_time_of(&self, response: &Response) {
        if let Some(at) = google_time_of(response) {
            self.google_time.store(at, Ordering::Relaxed);
        }
    }
}

impl LinkReader for LinkDrive {
    fn read(&self, file: &str, at_most: usize) -> Result<Vec<u8>, RoundError> {
        self.content(file, at_most)?.ok_or_else(|| {
            RoundError::new(Situation::Refused, "leer sin cuenta: es demasiado grande")
        })
    }

    fn work_file(&self, file: &WorkFile, at_most: usize) -> Result<WorkFileState, RoundError> {
        for _ in 0..LATE_READS {
            match self.content(&file.id, at_most.max(EMPTY_FILE.len()))? {
                None => return Ok(WorkFileState::TooLarge),
                Some(content) if content != EMPTY_FILE => {
                    return Ok(WorkFileState::Written(content))
                }
                Some(_) => {}
            }
            match self.upload_status(&file.upload_url)? {
                UploadStatus::Open => return Ok(WorkFileState::Free),
                UploadStatus::Dead => return Ok(WorkFileState::Burnt),
                UploadStatus::Unsettled => (self.service.wait)(Duration::from_secs(1)),
            }
        }
        Err(RoundError::new(
            Situation::Unreachable,
            "Drive no termina de mostrar un fichero ya subido",
        ))
    }

    fn google_time(&self) -> u64 {
        self.google_time.load(Ordering::Relaxed)
    }
}

impl LinkWriter for LinkDrive {
    fn write(&self, file: &WorkFile, content: &[u8]) {
        let request = self.uploads.put(&file.upload_url);
        let _ = self.service.uploading(request, &Arc::from(content)).send();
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
