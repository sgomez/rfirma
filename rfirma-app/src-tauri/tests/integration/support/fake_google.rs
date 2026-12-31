//! Un servidor de autorización de Google falso en `127.0.0.1`: comprueba PKCE, cliente y dirección de vuelta, y deja de aceptar lo revocado.

use std::collections::{BTreeMap, VecDeque};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rfirma_lib::rounds::adapters::google::GoogleService;
use rfirma_lib::rounds::domain::google::GoogleClient;
use serde_json::json;

use super::fake_drive::{GOOGLE_DATE, TOKEN};
use super::http_by_hand::{read_request, write_answer, Answer};

pub const CLIENT_ID: &str = "0000-prueba.apps.googleusercontent.com";
pub const CLIENT_SECRET: &str = "GOCSPX-el-secreto-del-cliente";
pub const OWN_CLIENT_ID: &str = "1111-propio.apps.googleusercontent.com";
pub const OWN_CLIENT_SECRET: &str = "GOCSPX-el-secreto-propio";
pub const DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
pub const REFRESH_PREFIX: &str = "1//refresco-";

/// Lo que la persona hace en la página de Google.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Person {
    #[default]
    Accepts,
    Declines,
    AcceptsWithoutDrive,
}

#[derive(Default)]
struct Desk {
    person: Person,
    lasts: u64,
    next_tokens: VecDeque<&'static str>,
    codes: BTreeMap<String, BTreeMap<String, String>>,
    valid: Vec<String>,
    minted: usize,
    authorizations: Vec<BTreeMap<String, String>>,
    asked: Vec<BTreeMap<String, String>>,
}

/// El servidor falso, vivo mientras viva la prueba.
#[derive(Clone)]
pub struct FakeGoogle {
    root: String,
    desk: Arc<Mutex<Desk>>,
}

impl FakeGoogle {
    /// Uno en el que la persona hace eso.
    pub fn where_the_person(person: Person) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("deberia haber un puerto libre");
        let port = listener.local_addr().expect("tiene direccion").port();
        let google = Self {
            root: format!("http://127.0.0.1:{port}"),
            desk: Arc::new(Mutex::new(Desk {
                person,
                lasts: 3600,
                ..Desk::default()
            })),
        };
        let serving = google.clone();
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let google = serving.clone();
                std::thread::spawn(move || google.attend(connection));
            }
        });
        google
    }

    /// Cómo se llega a él.
    pub fn service(&self) -> GoogleService {
        GoogleService {
            page: format!("{}/authorize", self.root),
            token: format!("{}/token", self.root),
            revocation: format!("{}/revoke", self.root),
        }
    }

    /// Los *tokens* de acceso que dará antes de dar el que vale.
    pub fn first_gives(&self, tokens: &[&'static str]) {
        self.desk().next_tokens.extend(tokens);
    }

    /// Los *tokens* de acceso duran tantos segundos.
    pub fn access_lasts(&self, seconds: u64) {
        self.desk().lasts = seconds;
    }

    /// La persona retira el permiso desde su cuenta.
    pub fn revoke_everything(&self) {
        self.desk().valid.clear();
    }

    /// Los *refresh tokens* que siguen valiendo.
    pub fn valid(&self) -> Vec<String> {
        self.desk().valid.clone()
    }

    /// Lo que se ha pedido en la página de Google.
    pub fn authorizations(&self) -> Vec<BTreeMap<String, String>> {
        self.desk().authorizations.clone()
    }

    /// Con qué cliente se ha pedido cada *token*.
    pub fn clients_asking(&self) -> Vec<String> {
        let desk = self.desk();
        desk.asked
            .iter()
            .map(|form| form["client_id"].clone())
            .collect()
    }

    /// Cuántas veces se ha pedido un *token* de esa forma.
    pub fn times_asked(&self, grant: &str) -> usize {
        let desk = self.desk();
        desk.asked
            .iter()
            .filter(|form| form["grant_type"] == grant)
            .count()
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn attend(&self, connection: TcpStream) {
        let Some((received, _, body)) = read_request(&connection) else {
            return;
        };
        let (path, query) = received
            .path
            .split_once('?')
            .unwrap_or((&received.path, ""));
        let answer = match (received.method.as_str(), path) {
            ("GET", "/authorize") => self.desk().authorized(fields(query.as_bytes())),
            ("POST", "/token") => self.desk().token(fields(&body)),
            ("POST", "/revoke") => self.desk().revoked(&fields(&body)["token"]),
            _ => Answer::status(400),
        };
        let _ = write_answer(connection, &answer, GOOGLE_DATE);
    }
}

fn fields(form: &[u8]) -> BTreeMap<String, String> {
    url::form_urlencoded::parse(form).into_owned().collect()
}

fn refused(error: &str) -> Answer {
    Answer::json(400, &json!({ "error": error }))
}

impl Desk {
    fn authorized(&mut self, asked: BTreeMap<String, String>) -> Answer {
        self.minted += 1;
        let code = format!("4/codigo-{}", self.minted);
        let mut back = url::Url::parse(&asked["redirect_uri"]).expect("es una direccion");
        back.query_pairs_mut().append_pair("state", &asked["state"]);
        if self.person == Person::Declines {
            back.query_pairs_mut().append_pair("error", "access_denied");
        } else {
            back.query_pairs_mut().append_pair("code", &code);
        }
        self.codes.insert(code, asked.clone());
        self.authorizations.push(asked);
        Answer {
            location: Some(back.into()),
            ..Answer::status(302)
        }
    }

    fn token(&mut self, form: BTreeMap<String, String>) -> Answer {
        self.asked.push(form.clone());
        let known = [
            (CLIENT_ID, CLIENT_SECRET),
            (OWN_CLIENT_ID, OWN_CLIENT_SECRET),
        ];
        if !known.contains(&(&form["client_id"], &form["client_secret"])) {
            return Answer::json(401, &json!({ "error": "invalid_client" }));
        }
        let mut granted = json!({
            "access_token": self.next_tokens.front().copied().unwrap_or(TOKEN),
            "expires_in": self.lasts,
            "scope": if self.person == Person::AcceptsWithoutDrive { "" } else { DRIVE_FILE },
            "token_type": "Bearer",
        });
        match form["grant_type"].as_str() {
            "authorization_code" => {
                let Some(asked) = self.codes.remove(&form["code"]) else {
                    return refused("invalid_grant");
                };
                let challenge =
                    URL_SAFE_NO_PAD.encode(openssl::sha::sha256(form["code_verifier"].as_bytes()));
                if asked["code_challenge"] != challenge
                    || asked["redirect_uri"] != form["redirect_uri"]
                {
                    return refused("invalid_grant");
                }
                let refresh = format!("{REFRESH_PREFIX}{}", self.minted);
                granted["refresh_token"] = json!(refresh);
                self.valid.push(refresh);
            }
            "refresh_token" if self.valid.contains(&form["refresh_token"]) => {}
            _ => return refused("invalid_grant"),
        }
        self.next_tokens.pop_front();
        Answer::json(200, &granted)
    }

    fn revoked(&mut self, token: &str) -> Answer {
        if !self.valid.iter().any(|valid| valid == token) {
            return refused("invalid_token");
        }
        self.valid.retain(|valid| valid != token);
        Answer::json(200, &json!({}))
    }
}

/// El cliente que acepta.
pub fn client() -> Option<GoogleClient> {
    GoogleClient::with(CLIENT_ID, CLIENT_SECRET)
}
