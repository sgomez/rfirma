//! Un Google Drive falso en `127.0.0.1`: guarda lo que se le sube, exige el *token* para lo de la cuenta y enseña sin él solo lo compartido por enlace.

use std::collections::BTreeMap;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use rfirma_lib::rounds::adapters::drive::DriveService;
use serde_json::{json, Value};

use super::http_by_hand::{read_request_telling, write_answer_telling, Answer, Received};

/// La dirección de la cuenta de quien organiza.
pub const ACCOUNT: &str = "marta@example.com";
/// El único *token* que vale.
pub const TOKEN: &str = "ya29.el-token-del-organizador";

/// La fecha que Google pone en sus respuestas mientras no se le cambie el reloj, el 10 de marzo de 2026 a las 9:00 UTC, en segundos desde 1970.
pub const GOOGLE_DATE: u64 = 1_773_133_200;

/// Lo que lleva un fichero de trabajo sin usar.
const EMPTY: &[u8] = b"RFIRMA-EMPTY\n";

/// La URL de subida de un fichero que todavía no existe, sin su número.
const ORIGINAL_SESSION: &str = "/new-file?session=";

/// Lo que se espera como mucho a que quien descarga mire la hora.
const LONGEST_LOOK: Duration = Duration::from_secs(10);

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
    /// No deja borrar, y no por exceso de peticiones.
    ForbidsDeleting,
    /// Rechaza por exceso de peticiones la primera vez que se le pide cada cosa.
    IsBusyTheFirstTime,
}

/// Qué deja Drive de varias escrituras simultáneas en el mismo fichero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    /// Se guarda una, y a quien la mandó se le dice que no; a las demás, que sí.
    Win,
    /// No se guarda ninguna y el fichero ya no se puede escribir.
    Burn,
    /// Se dan todas por perdidas y una aparece a los tres segundos.
    Late,
}

/// Qué pasa al subir algo a un fichero cuando se corta la conexión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Ha llegado, pero no la respuesta.
    AfterStoring,
    /// No ha llegado.
    BeforeStoring,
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

#[derive(Default)]
struct Shelf {
    behaviour: Behaviour,
    stored: BTreeMap<String, Stored>,
    public: Vec<String>,
    received: Vec<Received>,
    minted: usize,
    files_created: usize,
    clock: u64,
    times_read: usize,
    burnt: Vec<String>,
    late: BTreeMap<String, usize>,
    awaited: BTreeMap<String, (Collision, usize)>,
    colliding: BTreeMap<String, usize>,
    appearing: Vec<(u64, String, Vec<u8>)>,
    cuts: BTreeMap<String, Cut>,
    is_down: bool,
    misses_the_next: bool,
    cuts_this_answer: bool,
    is_disowned: bool,
    announced: BTreeMap<String, Value>,
    loses_the_next_original: bool,
    bytes_per_second: Option<usize>,
    partial: BTreeMap<String, Vec<u8>>,
    stops_reading_at: Option<usize>,
}

/// El Drive falso, vivo mientras viva la prueba.
#[derive(Clone)]
pub struct FakeDrive {
    root: String,
    shelf: Arc<Mutex<Shelf>>,
    collided: Arc<Condvar>,
    looked: Arc<Condvar>,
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
            collided: Arc::default(),
            looked: Arc::default(),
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

    /// Cómo se llega a él; esperar adelanta su reloj y no duerme.
    pub fn service(&self) -> DriveService {
        let shelf = Arc::clone(&self.shelf);
        let clock = Arc::clone(&self.shelf);
        let looked = Arc::clone(&self.looked);
        DriveService {
            api: self.root.clone(),
            download: format!("{}/uc", self.root),
            wait: Arc::new(move |time: Duration| {
                shelf.lock().expect("ningun hilo ha reventado").clock += time.as_secs();
            }),
            now: Arc::new(move || {
                let mut shelf = clock.lock().expect("ningun hilo ha reventado");
                shelf.times_read += 1;
                looked.notify_all();
                Duration::from_secs(shelf.clock)
            }),
            part_patience: Duration::from_secs(120),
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

    /// Las próximas `writers` escrituras en ese fichero se esperan unas a otras y chocan así.
    pub fn collide_on(&self, id: &str, collision: Collision, writers: usize) {
        let awaited = (collision, writers);
        self.shelf().awaited.insert(id.to_owned(), awaited);
    }

    /// Deja de contestar en cuanto alguien suba algo a ese fichero.
    pub fn cut_on_upload_to(&self, id: &str, cut: Cut) {
        self.shelf().cuts.insert(id.to_owned(), cut);
    }

    /// Contesta o no a partir de ahora.
    pub fn answers(&self, answers: bool) {
        self.shelf().is_down = !answers;
    }

    /// Deja sin contestar la próxima petición, y solo esa.
    pub fn misses_the_next(&self) {
        self.shelf().misses_the_next = true;
    }

    /// Corta la conexión cuando ya ha llegado el próximo original, sin guardarlo; lo demás sigue contestando.
    pub fn loses_the_next_original(&self) {
        self.shelf().loses_the_next_original = true;
    }

    /// Lo que sube y lo que baja va a esa velocidad desde ahora, en el reloj de Google.
    pub fn goes_at(&self, bytes_per_second: usize) {
        self.shelf().bytes_per_second = Some(bytes_per_second);
    }

    /// Deja de leer una petición cuando le han llegado tantos bytes, sin contestar ni colgar.
    pub fn stops_reading_at(&self, bytes: usize) {
        self.shelf().stops_reading_at = Some(bytes);
    }

    /// Lo que sube y lo que baja no tarda nada.
    pub fn goes_at_full_speed(&self) {
        self.shelf().bytes_per_second = None;
    }

    /// La hora de Google.
    pub fn now(&self) -> u64 {
        self.shelf().clock
    }

    /// Desde ahora la cuenta no alcanza lo guardado, como con otra cuenta; por enlace se sigue leyendo.
    pub fn belongs_to_another_account(&self) {
        self.shelf().is_disowned = true;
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

    /// Adelanta el reloj lo que se tarda en pasar de tener `from` bytes a tener `to`.
    fn moves(&self, from: usize, to: usize) {
        let mut shelf = self.shelf();
        if let Some(speed) = shelf.bytes_per_second {
            shelf.clock += (to / speed - from / speed) as u64;
        }
    }

    /// Espera a que quien descarga mire la hora tras las cabeceras: lo que cabe en el socket no le gasta tiempo antes.
    fn waits_for_a_look_after(&self, times_read: usize) {
        let unseen = |shelf: &mut Shelf| shelf.times_read == times_read;
        let waited = self
            .looked
            .wait_timeout_while(self.shelf(), LONGEST_LOOK, unseen);
        drop(waited.expect("ningun hilo ha reventado"));
    }

    fn attend(&self, connection: TcpStream) {
        let moves = |from, to| self.moves(from, to);
        let arrives = |from, to| {
            moves(from, to);
            let stops_at = self.shelf().stops_reading_at;
            while stops_at.is_some_and(|bytes| to >= bytes) {
                std::thread::park();
            }
        };
        let Some((received, headers, body)) = read_request_telling(&connection, &arrives) else {
            return;
        };
        let is_missed = std::mem::take(&mut self.shelf().misses_the_next);
        if is_missed || self.shelf().is_down {
            return;
        }
        let is_a_download = received.path.starts_with("/uc?");
        let is_an_original = received.path.starts_with(ORIGINAL_SESSION);
        if is_an_original && std::mem::take(&mut self.shelf().loses_the_next_original) {
            return;
        }
        let answer = self.answer(&received, &headers, &body);
        let mut shelf = self.shelf();
        shelf.received.push(received);
        let clock = shelf.clock;
        if std::mem::take(&mut shelf.cuts_this_answer) {
            shelf.is_down = true;
            return;
        }
        let times_read = shelf.times_read;
        let is_timed = is_a_download && shelf.bytes_per_second.is_some();
        drop(shelf);
        let leaves = |from, to| {
            if is_timed && from == 0 {
                self.waits_for_a_look_after(times_read);
            }
            moves(from, to);
        };
        let _ = write_answer_telling(connection, &answer, clock, &leaves);
    }

    fn answer(&self, asked: &Received, headers: &BTreeMap<String, String>, body: &[u8]) -> Answer {
        let (path, query) = asked.path.split_once('?').unwrap_or((&asked.path, ""));
        if path == "/uc" {
            return self.shelf().downloaded(parameter(query, "id"));
        }
        let range = headers.get("content-range").map(String::as_str);
        let is_an_original = asked.path.starts_with(ORIGINAL_SESSION);
        if is_an_original || path == "/session" {
            let id = parameter(query, "id");
            if range == Some("bytes */*") {
                return self.shelf().upload_status(id);
            }
            let whole = match range {
                Some(range) => match self.shelf().part_uploaded(&asked.path, range, body) {
                    Ok(whole) => whole,
                    Err(answer) => return answer,
                },
                None => body.to_vec(),
            };
            return match asked.path.strip_prefix(ORIGINAL_SESSION) {
                Some(session) => self.shelf().original_uploaded(session, &whole),
                None => self.uploaded(id, &whole),
            };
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
            ("GET", "/drive/v3/about") if query.starts_with("fields=user") => {
                Answer::json(200, &json!({"user": {"emailAddress": ACCOUNT}}))
            }
            ("GET" | "DELETE", _) if shelf.is_disowned => Answer::status(404),
            ("POST", "/drive/v3/files") => shelf.created(&metadata_in(body), Vec::new()),
            ("POST", "/upload/drive/v3/files") if query == "uploadType=resumable" => {
                let session = shelf.announced.len().to_string();
                shelf.announced.insert(session.clone(), metadata_in(body));
                Answer::located(format!("{}{ORIGINAL_SESSION}{session}", self.root))
            }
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
            ("GET", _) if query == "fields=parents" => shelf.parents_of(last_segment(path)),
            ("DELETE", _) => shelf.deleted(last_segment(path)),
            _ => Answer::status(400),
        }
    }
}

impl FakeDrive {
    /// Lo que contesta una URL de subida a la que se le manda el contenido.
    fn uploaded(&self, id: &str, body: &[u8]) -> Answer {
        let mut shelf = self.shelf();
        let Some((collision, writers)) = shelf.awaited.get(id).copied() else {
            return shelf.written(id, body);
        };
        let position = shelf.colliding.entry(id.to_owned()).or_default();
        *position += 1;
        let is_the_last = *position == writers;
        if !is_the_last {
            let waiting = |shelf: &mut Shelf| shelf.awaited.contains_key(id);
            let done = self.collided.wait_while(shelf, waiting);
            drop(done.expect("ningun hilo ha reventado"));
            return Answer::status(if collision == Collision::Win {
                200
            } else {
                503
            });
        }
        shelf.awaited.remove(id);
        self.collided.notify_all();
        match collision {
            Collision::Win => {
                shelf.written(id, body);
                return Answer::status(503);
            }
            Collision::Burn => {}
            Collision::Late => {
                let appears_at = shelf.clock + 3;
                shelf
                    .appearing
                    .push((appears_at, id.to_owned(), body.to_vec()));
            }
        }
        shelf.burnt.push(id.to_owned());
        Answer::status(400)
    }
}

impl Shelf {
    /// Todo lo subido si con esta parte está completo; si no, la respuesta de Drive a una parte.
    fn part_uploaded(
        &mut self,
        session: &str,
        range: &str,
        body: &[u8],
    ) -> Result<Vec<u8>, Answer> {
        let (part, total) = range
            .strip_prefix("bytes ")
            .and_then(|range| range.split_once('/'))
            .expect("es una parte");
        let (first, _) = part.split_once('-').expect("tiene principio");
        let total: usize = total.parse().expect("es un tamaño");
        let partial = self.partial.entry(session.to_owned()).or_default();
        let is_the_last = partial.len() + body.len() == total;
        let fits = is_the_last || body.len().is_multiple_of(256 * 1024);
        if first != partial.len().to_string() || !fits {
            return Err(Answer::status(400));
        }
        partial.extend_from_slice(body);
        if is_the_last {
            return Ok(self.partial.remove(session).expect("estaba"));
        }
        Err(Answer {
            range: Some(format!("bytes=0-{}", partial.len() - 1)),
            ..Answer::status(308)
        })
    }

    /// Crea el fichero que se había anunciado, con ese contenido.
    fn original_uploaded(&mut self, session: &str, content: &[u8]) -> Answer {
        match self.announced.get(session).cloned() {
            Some(metadata) => self.created(&metadata, content.to_vec()),
            None => Answer::status(404),
        }
    }

    /// Guarda en un fichero de trabajo que todavía se puede escribir.
    fn written(&mut self, id: &str, body: &[u8]) -> Answer {
        let cut = self.cuts.remove(id);
        self.cuts_this_answer = cut.is_some();
        let is_open = self.upload_status(id).status == 308;
        if !is_open || cut == Some(Cut::BeforeStoring) {
            return Answer::status(404);
        }
        self.stored.get_mut(id).expect("existe").content = body.to_vec();
        Answer::status(200)
    }

    fn show_what_was_late(&mut self) {
        let clock = self.clock;
        let shown = self
            .appearing
            .extract_if(.., |(at, _, _)| *at <= clock)
            .collect::<Vec<_>>();
        for (_, id, content) in shown {
            self.stored.get_mut(&id).expect("existe").content = content;
        }
    }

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
        if self.behaviour == Behaviour::ForbidsDeleting {
            return Answer::status(403);
        }
        if !self.stored.contains_key(id) {
            return Answer::status(404);
        }
        self.stored
            .retain(|own, stored| own != id && stored.parent.as_deref() != Some(id));
        Answer::status(204)
    }

    fn parents_of(&self, id: &str) -> Answer {
        match self.stored.get(id) {
            Some(stored) => Answer::json(200, &json!({ "parents": [stored.parent] })),
            None => Answer::status(404),
        }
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
        self.show_what_was_late();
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
