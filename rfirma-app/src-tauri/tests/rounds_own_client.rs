//! El cliente de Google propio de quien organiza, contra un servidor de autorización y un Drive falsos (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/fake_google.rs"]
mod fake_google;
#[allow(dead_code)]
#[path = "support/google_session.rs"]
mod google_session;

use std::path::Path;
use std::sync::Arc;

use fake_drive::{Behaviour, FakeDrive};
use fake_google::{
    client, FakeGoogle, Person, CLIENT_ID, CLIENT_SECRET, OWN_CLIENT_ID, OWN_CLIENT_SECRET,
};
use google_session::{create_with, sign_in, situation_of, Keyring};
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::adapters::google::GoogleService;
use rfirma_lib::rounds::domain::error::Situation;
use rfirma_lib::rounds::domain::google::{GoogleClient, SessionState};
use rfirma_lib::rounds::ports::DriveAccess as _;
use rfirma_lib::rounds::GoogleSession;
use rfirma_lib::signing::adapters::memory::Memory;

/// El nombre con el que el llavero guarda el secreto del cliente propio.
const SECRET_ENTRY: &str = "google-client-secret";

/// El fichero que descarga la consola, con direcciones que no son las de Google de la prueba.
fn downloaded(kind: &str, id: &str, secret: &str) -> Vec<u8> {
    serde_json::json!({ kind: {
        "client_id": id,
        "client_secret": secret,
        "project_id": "proyecto",
        "auth_uri": "http://127.0.0.1:1/auth",
        "token_uri": "http://127.0.0.1:1/token",
        "redirect_uris": ["http://localhost"],
    }})
    .to_string()
    .into_bytes()
}

fn own_file() -> Vec<u8> {
    downloaded("installed", OWN_CLIENT_ID, OWN_CLIENT_SECRET)
}

/// Un equipo: su llavero, su configuración en disco y el servidor de Google.
struct Desk {
    google: FakeGoogle,
    keyring: Keyring,
    home: tempfile::TempDir,
}

impl Desk {
    fn with(keyring: Keyring) -> Self {
        Self {
            google: FakeGoogle::where_the_person(Person::Accepts),
            keyring,
            home: tempfile::tempdir().expect("hay directorio temporal"),
        }
    }

    fn new() -> Self {
        Self::with(Keyring::default())
    }

    /// Un arranque de rFirma que lleva ese cliente.
    fn start(&self, built_in: Option<GoogleClient>) -> Arc<GoogleSession> {
        self.start_against(built_in, self.google.service())
    }

    fn start_against(
        &self,
        built_in: Option<GoogleClient>,
        google: GoogleService,
    ) -> Arc<GoogleSession> {
        Arc::new(GoogleSession::with(
            built_in,
            google,
            self.keyring.factory(),
            Arc::new(Memory::at(&Paths::under(self.home.path()))),
        ))
    }

    fn configuration_on_disk(&self) -> String {
        let file = Paths::under(self.home.path()).config_file();
        std::fs::read_to_string(file).unwrap_or_default()
    }

    fn asked_as(&self) -> Vec<String> {
        let authorizations = self.google.authorizations();
        authorizations
            .iter()
            .map(|asked| asked["client_id"].clone())
            .collect()
    }
}

#[test]
fn the_own_client_rules_over_the_one_of_rfirma() {
    let desk = Desk::new();
    desk.google.access_lasts(0);
    let session = desk.start(client());

    assert_eq!(
        session.use_own_client(&own_file()),
        Ok(SessionState::SignedOut)
    );
    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));
    session.access_token().expect("se renueva");

    assert_eq!(session.own_client_id().as_deref(), Some(OWN_CLIENT_ID));
    assert_eq!(desk.asked_as(), [OWN_CLIENT_ID]);
    assert_eq!(desk.google.clients_asking(), [OWN_CLIENT_ID, OWN_CLIENT_ID]);
}

#[test]
fn a_build_without_the_client_of_rfirma_creates_rounds_with_the_own_one() {
    let desk = Desk::new();
    let session = desk.start(None);
    assert_eq!(session.state(), SessionState::NoClient);

    assert_eq!(
        session.use_own_client(&own_file()),
        Ok(SessionState::SignedOut)
    );
    sign_in(&session).expect("se inicia sesion");

    assert!(create_with(&session, &FakeDrive::that(Behaviour::Ordinary)).is_ok());
}

#[test]
fn the_secret_stays_in_the_keyring_and_only_the_identifier_is_configured() {
    let desk = Desk::new();
    desk.start(None)
        .use_own_client(&own_file())
        .expect("se pone");

    let written = desk.configuration_on_disk();
    assert!(written.contains(OWN_CLIENT_ID), "{written}");
    assert!(!written.contains(OWN_CLIENT_SECRET), "{written}");
    assert!(!written.contains("127.0.0.1:1"), "{written}");
    assert_eq!(desk.keyring.held(), [OWN_CLIENT_SECRET]);
    assert!(files_under(desk.home.path())
        .iter()
        .all(|content| !content.contains(OWN_CLIENT_SECRET)));

    let restarted = desk.start(client());
    assert_eq!(sign_in(&restarted), Ok(SessionState::SignedIn));
    assert_eq!(desk.asked_as(), [OWN_CLIENT_ID]);
}

#[test]
fn putting_changing_and_removing_the_client_each_close_the_session() {
    let desk = Desk::new();
    let session = desk.start(client());
    let other = downloaded("installed", OWN_CLIENT_ID, OWN_CLIENT_SECRET);
    let changes: [&dyn Fn() -> _; 3] = [
        &|| session.use_own_client(&own_file()),
        &|| session.use_own_client(&other),
        &|| session.forget_own_client(),
    ];

    for (step, change) in changes.iter().enumerate() {
        sign_in(&session).expect("se inicia sesion");
        assert_eq!(desk.google.valid().len(), 1, "{step}");

        assert_eq!(change(), Ok(SessionState::SignedOut), "{step}");

        assert!(desk.google.valid().is_empty(), "{step}: no se ha revocado");
        assert_eq!(
            situation_of(session.access_token()),
            Situation::SessionNeeded,
            "{step}"
        );
    }
}

#[test]
fn removing_the_own_client_goes_back_to_the_one_of_rfirma() {
    let desk = Desk::new();
    let session = desk.start(client());
    session.use_own_client(&own_file()).expect("se pone");
    assert_eq!(session.own_client_id().as_deref(), Some(OWN_CLIENT_ID));

    session.forget_own_client().expect("se quita");

    assert_eq!(session.own_client_id(), None);
    assert!(desk.keyring.held().is_empty());
    assert!(!desk.configuration_on_disk().contains(OWN_CLIENT_ID));
    sign_in(&session).expect("se inicia sesion");
    assert_eq!(desk.asked_as(), [CLIENT_ID]);
}

#[test]
fn removing_when_there_is_no_own_client_leaves_the_session() {
    let desk = Desk::new();
    let session = desk.start(client());
    sign_in(&session).expect("se inicia sesion");

    assert_eq!(session.forget_own_client(), Ok(SessionState::SignedIn));
}

#[test]
fn what_is_not_a_desktop_client_is_rejected_saying_why_and_changes_nothing() {
    let desk = Desk::new();
    let session = desk.start(client());
    sign_in(&session).expect("se inicia sesion");
    let service_account = br#"{"type":"service_account","private_key":"x"}"#.to_vec();
    let too_long = [own_file(), vec![b' '; 100_000]].concat();
    let rejected = [
        (
            downloaded("web", OWN_CLIENT_ID, OWN_CLIENT_SECRET),
            Situation::ClientNotDesktop,
        ),
        (b"no es JSON".to_vec(), Situation::ClientFileInvalid),
        (service_account, Situation::ClientFileInvalid),
        (
            downloaded("installed", OWN_CLIENT_ID, ""),
            Situation::ClientFileInvalid,
        ),
        (
            downloaded("installed", "", OWN_CLIENT_SECRET),
            Situation::ClientFileInvalid,
        ),
        (too_long, Situation::ClientFileInvalid),
    ];

    for (file, why) in rejected {
        assert_eq!(situation_of(session.use_own_client(&file)), why);
    }

    assert_eq!(session.state(), SessionState::SignedIn);
    assert_eq!(session.own_client_id(), None);
}

#[test]
fn without_a_keyring_the_own_client_lasts_as_long_as_rfirma() {
    for error in [KeyringError::NoKeyring, KeyringError::KeyNotDelivered] {
        let desk = Desk::with(Keyring::failing_with(error));
        let session = desk.start(None);

        assert_eq!(
            session.use_own_client(&own_file()),
            Ok(SessionState::SignedOut),
            "{error:?}"
        );

        assert_eq!(session.own_client_id().as_deref(), Some(OWN_CLIENT_ID));
        assert_eq!(sign_in(&session), Ok(SessionState::SignedInUntilExit));
        let written = desk.configuration_on_disk();
        assert!(!written.contains(OWN_CLIENT_ID), "{written}");
        assert_eq!(desk.start(None).own_client_id(), None);
    }
}

#[test]
fn a_secret_the_keyring_no_longer_gives_does_not_fall_back_to_the_client_of_rfirma() {
    for (error, why) in [
        (KeyringError::NoKeyring, Situation::NoGoogleClient),
        (KeyringError::AccessDenied, Situation::KeyringDenied),
    ] {
        let desk = Desk::new();
        desk.start(client())
            .use_own_client(&own_file())
            .expect("se pone");
        desk.keyring.starts_failing_with(error);

        let restarted = desk.start(client());

        assert_eq!(restarted.state(), SessionState::NoClient);
        assert_eq!(restarted.own_client_id().as_deref(), Some(OWN_CLIENT_ID));
        assert_eq!(situation_of(sign_in(&restarted)), why, "{error:?}");
        assert_eq!(situation_of(restarted.access_token()), why, "{error:?}");
    }
}

#[test]
fn whoever_denies_the_secret_of_the_client_is_only_asked_again_when_they_do_something() {
    let desk = Desk::new();
    desk.start(None)
        .use_own_client(&own_file())
        .expect("se pone");
    let restarted = desk.start(None);
    let before = desk.keyring.times_read(SECRET_ENTRY);
    desk.keyring
        .refuses_to_read(Some(KeyringError::AccessDenied));

    assert_eq!(restarted.state(), SessionState::NoClient);
    assert_eq!(restarted.state(), SessionState::NoClient);
    assert_eq!(desk.keyring.times_read(SECRET_ENTRY), before + 1);

    desk.keyring.refuses_to_read(None);
    assert_eq!(sign_in(&restarted), Ok(SessionState::SignedIn));
    assert_eq!(desk.keyring.times_read(SECRET_ENTRY), before + 2);
}

#[test]
fn the_secret_of_the_client_is_read_once_until_the_client_changes() {
    let desk = Desk::new();
    desk.start(None)
        .use_own_client(&own_file())
        .expect("se pone");
    let restarted = desk.start(None);

    sign_in(&restarted).expect("se inicia sesion");
    restarted.state();
    restarted.access_token().expect("hay sesion");
    assert_eq!(desk.keyring.times_read(SECRET_ENTRY), 1);

    let other = downloaded("installed", CLIENT_ID, CLIENT_SECRET);
    restarted.use_own_client(&other).expect("se cambia");
    sign_in(&restarted).expect("se inicia sesion");
    assert_eq!(desk.asked_as(), [OWN_CLIENT_ID, CLIENT_ID]);

    restarted.forget_own_client().expect("se quita");
    assert_eq!(restarted.state(), SessionState::NoClient);
}

#[test]
fn a_client_is_not_changed_while_a_denied_keyring_may_keep_the_old_session() {
    let desk = Desk::new();
    sign_in(&desk.start(client())).expect("se inicia sesion");
    let restarted = desk.start(client());
    desk.keyring.starts_failing_with(KeyringError::AccessDenied);

    let result = restarted.use_own_client(&own_file());

    assert_eq!(situation_of(result), Situation::KeyringDenied);
    assert_eq!(restarted.own_client_id(), None);
}

#[test]
fn a_client_is_not_changed_while_the_old_session_stays_alive_in_the_keyring() {
    let desk = Desk::new();
    let mut google = desk.google.service();
    google.revocation = "http://127.0.0.1:1/revoke".to_owned();
    let session = desk.start_against(client(), google);
    sign_in(&session).expect("se inicia sesion");
    desk.keyring.refuses_to_forget(KeyringError::AccessDenied);

    let result = session.use_own_client(&own_file());

    assert_eq!(situation_of(result), Situation::Unexpected);
    assert_eq!(session.own_client_id(), None);
}

fn files_under(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("la carpeta existe") {
        let path = entry.expect("se lee").path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(std::fs::read_to_string(&path).unwrap_or_default());
        }
    }
    found
}
