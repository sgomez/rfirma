//! Un Google Drive falso en `127.0.0.1`: guarda lo que se le sube, exige el *token* para lo de la cuenta y enseña sin él solo lo compartido por enlace.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rfirma_lib::rounds::adapters::drive::DriveService;
use serde_json::{json, Value};

/// El único *token* que vale.
pub const TOKEN: &str = "ya29.el-token-del-organizador";

/// La fecha que Google pone en sus respuestas mientras no se le cambie el reloj, el 10 de marzo de 2026 a las 9:00 UTC, en segundos desde 1970.
pub const GOOGLE_DATE: u64 = 1_773_133_200;

/// Lo que lleva un fichero de trabajo sin usar.
const EMPTY: &[u8] = b"RFIRMA-EMPTY\n";

/// En qué se aparta el servicio de una cuenta corriente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Behaviour {
    /// Una cuenta corriente.
    #[default]
    Ordinary,
    /// La organización rechaza el permiso para cualquiera.
    ForbidsThePermission,
    /// Acepta el permiso, pero la descarga sin cuenta lleva a la página de inicio de sesión.
    AsksToSignIn,
    /// Se queda sin contestar bien después de crear tantos ficheros.
    BreaksAfter(usize),
    /// Lo mismo, y tampoco deja borrar.
    BreaksForGoodAfter(usize),
    /// Rechaza por exceso de peticiones la primera vez que se le pide cada cosa.
    IsBusyTheFirstTime,
}

/// Lo que hay guardado: una carpeta o un fichero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub is_a_folder: bool,
    pub content: Vec<u8>,
}

/// Una petición recibida.
#[derive(Clone, Debug)]
pub struct Received {
    pub method: String,
    pub path: String,
    pub authorization: Option<String>,
}

#[derive(Default)]
struct Shelf {
    behaviour: Behaviour,
    stored: BTreeMap<String, Stored>,
    public: Vec<String>,
    received: Vec<Received>,
    minted: usize,
    files_created: usize,
    clock: u64,
    burnt: Vec<String>,
    late: BTreeMap<String, usize>,
}

/// El Drive falso, vivo mientras viva la prueba.
#[derive(Clone)]
pub struct FakeDrive {
    root: String,
    shelf: Arc<Mutex<Shelf>>,
}

impl FakeDrive {
    /// Uno que se porta así.
    pub fn that(behaviour: Behaviour) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("deberia haber un puerto libre");
        let port = listener.local_addr().expect("tiene direccion").port();
        let drive = Self {
            root: format!("http://127.0.0.1:{port}"),
            shelf: Arc::new(Mutex::new(Shelf {
                behaviour,
                clock: GOOGLE_DATE,
                ..Shelf::default()
            })),
        };
        let serving = drive.clone();
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let drive = serving.clone();
                std::thread::spawn(move || drive.attend(connection));
            }
        });
        drive
    }

    /// Cómo se llega a él, sin esperar entre reintentos.
    pub fn service(&self) -> DriveService {
        DriveService {
            api: self.root.clone(),
            download: format!("{}/uc", self.root),
            wait: |_: Duration| {},
        }
    }

    /// Todo lo que hay guardado, por orden de creación.
    pub fn stored(&self) -> Vec<Stored> {
        self.shelf().stored.values().cloned().collect()
    }

    /// Los ficheros guardados, sin las carpetas.
    pub fn files(&self) -> Vec<Stored> {
        self.stored()
            .into_iter()
            .filter(|stored| !stored.is_a_folder)
            .collect()
    }

    /// El contenido del fichero con ese identificador.
    pub fn content_of(&self, id: &str) -> Vec<u8> {
        self.shelf().stored[id].content.clone()
    }

    /// Escribe un fichero de trabajo, que ya no se puede volver a escribir.
    pub fn write(&self, id: &str, content: Vec<u8>) {
        let mut shelf = self.shelf();
        shelf.stored.get_mut(id).expect("existe").content = content;
    }

    /// Gasta la URL de subida de un fichero sin guardar nada, como una colisión.
    pub fn burn(&self, id: &str) {
        self.shelf().burnt.push(id.to_owned());
    }

    /// Enseña vacío un fichero ya escrito las próximas `reads` veces que se lea.
    pub fn show_late(&self, id: &str, reads: usize) {
        self.shelf().late.insert(id.to_owned(), reads);
    }

    /// Borra todo, como quien cancela la ronda.
    pub fn delete_everything(&self) {
        self.shelf().stored.clear();
    }

    /// Pone el reloj de Google a esa hora, en segundos desde 1970.
    pub fn set_the_clock(&self, at: u64) {
        self.shelf().clock = at;
    }

    /// Lo que se le ha pedido.
    pub fn received(&self) -> Vec<Received> {
        self.shelf().received.clone()
    }

    fn shelf(&self) -> std::sync::MutexGuard<'_, Shelf> {
        self.shelf.lock().expect("ningun hilo ha reventado")
    }

    fn attend(&self, connection: TcpStream) {
        let Some((received, headers, body)) = read_request(&connection) else {
            return;
        };
        let answer = self.answer(&received, &headers, &body);
        self.shelf().received.push(received);
        let clock = self.shelf().clock;
        let _ = write_answer(connection, &answer, clock);
    }

    fn answer(&self, asked: &Received, headers: &BTreeMap<String, String>, body: &[u8]) -> Answer {
        let (path, query) = asked.path.split_once('?').unwrap_or((&asked.path, ""));
        if path == "/uc" {
            return self.shelf().downloaded(parameter(query, "id"));
        }
        if path == "/session" {
            return self.shelf().upload_status(parameter(query, "id"));
        }
        if asked.authorization.as_deref() != Some(&format!("Bearer {TOKEN}")) {
            return Answer::status(401);
        }
        let mut shelf = self.shelf();
        if shelf.is_busy_with(asked) {
            return Answer::json(
                403,
                &json!({"error": {"errors": [{"reason": "userRateLimitExceeded"}]}}),
            );
        }
        let kind = headers.get("content-type").cloned().unwrap_or_default();
        match (asked.method.as_str(), path) {
            ("POST", "/drive/v3/files") => shelf.created(&metadata_in(body), Vec::new()),
            ("POST", "/upload/drive/v3/files") => {
                let (metadata, content) = split_multipart(&kind, body);
                shelf.created(&metadata, content)
            }
            ("POST", _) if path.ends_with("/permissions") => shelf.shared(path, body),
            ("PATCH", _) if query == "uploadType=resumable" => {
                let id = last_segment(path);
                if shelf.stored.contains_key(id) {
                    Answer::located(format!("{}/session?id={id}", self.root))
                } else {
                    Answer::status(404)
                }
            }
            ("DELETE", _) => shelf.deleted(last_segment(path)),
            _ => Answer::status(400),
        }
    }
}

impl Shelf {
    fn is_broken(&self) -> bool {
        match self.behaviour {
            Behaviour::BreaksAfter(files) | Behaviour::BreaksForGoodAfter(files) => {
                self.files_created >= files
            }
            _ => false,
        }
    }

    fn is_busy_with(&self, asked: &Received) -> bool {
        self.behaviour == Behaviour::IsBusyTheFirstTime
            && !self
                .received
                .iter()
                .any(|before| before.method == asked.method && before.path == asked.path)
    }

    fn created(&mut self, metadata: &Value, content: Vec<u8>) -> Answer {
        if self.is_broken() {
            return Answer::status(503);
        }
        let is_a_folder = metadata["mimeType"] == "application/vnd.google-apps.folder";
        self.minted += 1;
        self.files_created += usize::from(!is_a_folder);
        let id = format!("1fake{:024}", self.minted);
        self.stored.insert(
            id.clone(),
            Stored {
                id: id.clone(),
                name: text(&metadata["name"]),
                parent: metadata["parents"].get(0).map(text),
                is_a_folder,
                content,
            },
        );
        Answer::json(200, &json!({ "id": id }))
    }

    fn shared(&mut self, path: &str, body: &[u8]) -> Answer {
        if self.behaviour == Behaviour::ForbidsThePermission {
            return Answer::json(
                403,
                &json!({"error": {"errors": [{"reason": "publishOutNotPermitted"}]}}),
            );
        }
        let permission = metadata_in(body);
        if permission != json!({"type": "anyone", "role": "reader"}) {
            return Answer::status(400);
        }
        let folder = path.split('/').nth_back(1).unwrap_or_default();
        self.public.push(folder.to_owned());
        Answer::json(200, &json!({}))
    }

    fn deleted(&mut self, id: &str) -> Answer {
        if matches!(self.behaviour, Behaviour::BreaksForGoodAfter(_)) {
            return Answer::status(503);
        }
        self.stored
            .retain(|own, stored| own != id && stored.parent.as_deref() != Some(id));
        Answer::status(204)
    }

    /// Lo que contesta una URL de subida a la que solo se le pregunta cuánto tiene.
    fn upload_status(&self, id: &str) -> Answer {
        match self.stored.get(id) {
            None => Answer::status(404),
            Some(_) if self.burnt.iter().any(|burnt| burnt == id) => Answer::status(404),
            Some(stored) if stored.content == EMPTY => Answer::status(308),
            Some(_) => Answer::status(200),
        }
    }

    fn is_shown_late(&mut self, id: &str) -> bool {
        self.late.get_mut(id).is_some_and(|reads| {
            let is_late = *reads > 0;
            *reads = reads.saturating_sub(1);
            is_late
        })
    }

    fn downloaded(&mut self, id: &str) -> Answer {
        let is_late = self.is_shown_late(id);
        let Some(stored) = self.stored.get(id) else {
            return Answer::status(404);
        };
        let is_public = stored
            .parent
            .as_ref()
            .is_some_and(|folder| self.public.contains(folder));
        if !is_public || self.behaviour == Behaviour::AsksToSignIn {
            return Answer {
                kind: "text/html; charset=utf-8",
                body: b"<html>Inicia sesion</html>".to_vec(),
                ..Answer::status(200)
            };
        }
        Answer {
            kind: "application/octet-stream",
            body: if is_late {
                EMPTY.to_vec()
            } else {
                stored.content.clone()
            },
            ..Answer::status(200)
        }
    }
}

/// Una respuesta por escribir.
pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub location: Option<String>,
    pub body: Vec<u8>,
}

impl Answer {
    /// Solo el código.
    pub fn status(status: u16) -> Self {
        Self {
            status,
            kind: "application/json",
            location: None,
            body: Vec::new(),
        }
    }

    /// Con ese cuerpo.
    pub fn json(status: u16, body: &Value) -> Self {
        Self {
            body: body.to_string().into_bytes(),
            ..Self::status(status)
        }
    }

    fn located(url: String) -> Self {
        Self {
            location: Some(url),
            ..Self::status(200)
        }
    }
}

/// La petición, con sus cabeceras y su cuerpo.
pub fn read_request(
    connection: &TcpStream,
) -> Option<(Received, BTreeMap<String, String>, Vec<u8>)> {
    let mut reader = BufReader::new(connection);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut words = first.split_whitespace();
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        headers.insert(name.to_ascii_lowercase(), value.to_owned());
    }
    let length = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let received = Received {
        method,
        path,
        authorization: headers.get("authorization").cloned(),
    };
    Some((received, headers, body))
}

/// Contesta con la hora de ese reloj y cierra.
pub fn write_answer(mut connection: TcpStream, answer: &Answer, clock: u64) -> std::io::Result<()> {
    let location = answer
        .location
        .as_ref()
        .map(|url| format!("Location: {url}\r\n"))
        .unwrap_or_default();
    let date = chrono::DateTime::from_timestamp(clock.try_into().expect("cabe"), 0)
        .expect("es una fecha")
        .format("%a, %d %b %Y %H:%M:%S GMT");
    write!(
        connection,
        "HTTP/1.1 {} -\r\nDate: {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{location}\
         Connection: close\r\n\r\n",
        answer.status,
        date,
        answer.kind,
        answer.body.len()
    )?;
    connection.write_all(&answer.body)
}

fn split_multipart(kind: &str, body: &[u8]) -> (Value, Vec<u8>) {
    let boundary = kind.split_once("boundary=").expect("lleva separador").1;
    let separator = format!("--{boundary}").into_bytes();
    let starts: Vec<usize> = body
        .windows(separator.len())
        .enumerate()
        .filter(|(_, window)| *window == separator)
        .map(|(at, _)| at)
        .collect();
    let [first, second, end] = starts[..] else {
        panic!("tienen que ser dos partes: {starts:?}");
    };
    let part = |from: usize, to: usize| {
        let part = &body[from..to - 2];
        let head = part
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("cada parte tiene cabeceras");
        part[head + 4..].to_vec()
    };
    (metadata_in(&part(first, second)), part(second, end))
}

fn metadata_in(body: &[u8]) -> Value {
    serde_json::from_slice(body).expect("los metadatos son JSON")
}

fn text(value: &Value) -> String {
    value.as_str().expect("es un texto").to_owned()
}

fn last_segment(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

/// El valor de un parámetro, sin decodificar.
pub fn parameter<'a>(query: &'a str, name: &str) -> &'a str {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
        .unwrap_or_default()
}
