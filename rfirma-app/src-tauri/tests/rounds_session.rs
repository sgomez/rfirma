//! La sesión de Google de quien organiza, con los adaptadores de verdad contra un servidor de autorización y un Drive falsos (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[path = "support/fake_google.rs"]
#[allow(dead_code)]
mod fake_google;
#[path = "support/google_session.rs"]
mod google_session;

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use fake_drive::{Behaviour, FakeDrive, TOKEN};
use fake_google::{client, FakeGoogle, Person, CLIENT_SECRET, DRIVE_FILE, REFRESH_PREFIX};
use google_session::{
    create_with, rounds_of, sign_in, situation_of, visit, way_back_in, Keyring, GOODBYE,
};
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::adapters::views::GoogleSessionView;
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::google::{GoogleClient, SessionState};
use rfirma_lib::rounds::ports::DriveAccess as _;
use rfirma_lib::rounds::{GoogleSession, OwnClientSettings};
use rfirma_lib::signing::adapters::memory::Memory;

fn no_own_client() -> OwnClientSettings {
    Arc::new(Memory::at(&Paths::under("/nonexistent")))
}

/// Un arranque de rFirma con ese servidor y ese llavero.
fn session_on(google: &FakeGoogle, keyring: &Keyring) -> Arc<GoogleSession> {
    Arc::new(GoogleSession::with(
        client(),
        google.service(),
        keyring.factory(),
        no_own_client(),
    ))
}

fn signed_in(google: &FakeGoogle, keyring: &Keyring) -> Arc<GoogleSession> {
    let session = session_on(google, keyring);
    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));
    session
}

#[test]
fn signing_in_once_is_enough_to_create_rounds_also_after_a_restart() {
    let (google, keyring) = (
        FakeGoogle::where_the_person(Person::Accepts),
        Keyring::default(),
    );
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let session = session_on(&google, &keyring);
    assert_eq!(session.state(), SessionState::SignedOut);

    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));

    assert!(create_with(&session, &drive).is_ok());
    assert_eq!(keyring.held(), google.valid());
    let restarted = session_on(&google, &keyring);
    assert_eq!(restarted.state(), SessionState::SignedIn);
    assert!(create_with(&restarted, &drive).is_ok());
    assert_eq!(google.authorizations().len(), 1);
}

#[test]
fn the_account_of_the_session_is_known_by_its_address() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let session = signed_in(&google, &Keyring::default());

    let address = rounds_of(&session, &drive).account_email();

    assert_eq!(address, Ok(fake_drive::ACCOUNT.to_owned()));
}

#[test]
fn only_the_files_of_rfirma_are_asked_for_with_pkce_and_a_new_state_each_time() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());

    sign_in(&session).expect("se inicia sesion");
    sign_in(&session).expect("se inicia sesion otra vez");

    let asked = google.authorizations();
    for each in &asked {
        assert_eq!(each["scope"], DRIVE_FILE);
        assert_eq!(each["response_type"], "code");
        assert_eq!(each["code_challenge_method"], "S256");
        assert!(each["redirect_uri"].starts_with("http://127.0.0.1:"));
    }
    assert_ne!(asked[0]["state"], asked[1]["state"]);
    assert_ne!(asked[0]["code_challenge"], asked[1]["code_challenge"]);
}

#[test]
fn the_browser_is_left_on_a_page_that_sends_the_person_back() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let page = Mutex::new(None);

    session
        .sign_in(GOODBYE, &|url| {
            *page.lock().unwrap() = Some(visit(url));
            Ok(())
        })
        .expect("se inicia sesion");

    let page = page.lock().unwrap().take().expect("se ha abierto");
    assert!(page.join().expect("la pagina llega").contains(GOODBYE));
}

#[test]
fn an_answer_nobody_asked_for_is_not_taken_and_the_real_one_still_is() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let rejected = Mutex::new(None);

    let state = session.sign_in(GOODBYE, &|url| {
        let (back, url) = (way_back_in(url), url.to_owned());
        *rejected.lock().unwrap() = Some(std::thread::spawn(move || {
            let forged = ["/?code=ajeno&state=ajeno", "/?code=ajeno", "/favicon.ico"];
            let pages = forged.map(|forged| visit(&format!("{back}{forged}")).join());
            visit(&url);
            pages
        }));
        Ok(())
    });

    assert_eq!(state, Ok(SessionState::SignedIn));
    let rejected = rejected.into_inner().unwrap().expect("se ha abierto");
    for page in rejected.join().expect("se visitan") {
        assert!(!page.expect("contesta").contains(GOODBYE));
    }
}

#[test]
fn a_browser_that_connects_and_says_nothing_holds_nobody_up() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let silent = Mutex::new(None);

    let state = session.sign_in(GOODBYE, &|url| {
        let back = way_back_in(url).replace("http://", "");
        *silent.lock().unwrap() = Some(TcpStream::connect(back).expect("conecta"));
        visit(url);
        Ok(())
    });

    assert_eq!(state, Ok(SessionState::SignedIn));
}

#[test]
fn a_cancelled_sign_in_leaves_things_as_they_were_and_can_be_repeated() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let back = Mutex::new(String::new());

    let cancelled = session.sign_in(GOODBYE, &|url| {
        *back.lock().unwrap() = url.to_owned();
        session.cancel_sign_in();
        Ok(())
    });

    assert_eq!(cancelled, Ok(SessionState::SignedOut));
    assert_eq!(google.times_asked("authorization_code"), 0);
    let late = reqwest::blocking::get(back.into_inner().unwrap());
    assert!(late.is_err(), "ya no escucha nadie");
    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));
}

#[test]
fn starting_again_drops_the_sign_in_that_was_waiting() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let second = Mutex::new(None);

    let first = session.sign_in(GOODBYE, &|_| {
        *second.lock().unwrap() = Some(sign_in(&session));
        Ok(())
    });

    assert_eq!(
        second.into_inner().unwrap(),
        Some(Ok(SessionState::SignedIn))
    );
    assert_eq!(first, Ok(SessionState::SignedIn), "dice como ha quedado");
    assert_eq!(google.times_asked("authorization_code"), 1);
}

#[test]
fn whoever_declines_in_google_or_withholds_drive_is_simply_not_signed_in() {
    for person in [Person::Declines, Person::AcceptsWithoutDrive] {
        let google = FakeGoogle::where_the_person(person);
        let keyring = Keyring::default();
        let session = session_on(&google, &keyring);

        assert_eq!(sign_in(&session), Ok(SessionState::SignedOut), "{person:?}");
        assert!(keyring.held().is_empty(), "{person:?}");
        assert_eq!(
            google.authorizations().len(),
            1,
            "{person:?}: llega a Google"
        );
    }
}

#[test]
fn a_browser_that_does_not_open_is_told_and_nobody_keeps_waiting() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());

    let result = session.sign_in(GOODBYE, &|_| {
        Err(RoundError::new(Situation::Unexpected, "sin navegador"))
    });

    assert_eq!(situation_of(result), Situation::Unexpected);
}

#[test]
fn without_a_keyring_the_session_lasts_as_long_as_rfirma_and_it_is_known() {
    for error in [KeyringError::NoKeyring, KeyringError::AccessDenied] {
        let google = FakeGoogle::where_the_person(Person::Accepts);
        let keyring = Keyring::failing_with(error);
        let session = session_on(&google, &keyring);

        assert_eq!(sign_in(&session), Ok(SessionState::SignedInUntilExit));

        assert_eq!(session.state(), SessionState::SignedInUntilExit);
        let drive = FakeDrive::that(Behaviour::Ordinary);
        assert!(create_with(&session, &drive).is_ok());
        let restarted = session_on(&google, &keyring);
        assert_eq!(restarted.state(), SessionState::SignedOut);
    }
}

#[test]
fn a_denied_keyring_is_not_taken_for_having_no_session() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    let session = session_on(&google, &keyring);
    keyring.refuses_to_read(Some(KeyringError::AccessDenied));

    let refused = create_with(&session, &FakeDrive::that(Behaviour::Ordinary));

    assert_eq!(situation_of(refused), Situation::KeyringClosed);
    keyring.refuses_to_read(None);
    assert!(
        session.access_token().is_ok(),
        "la persona lo intenta otra vez"
    );
    assert_eq!(session.state(), SessionState::SignedIn);
    assert_eq!(google.authorizations().len(), 1);
}

#[test]
fn whoever_denies_the_keyring_is_only_asked_again_when_they_do_something() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    let session = session_on(&google, &keyring);
    keyring.refuses_to_read(Some(KeyringError::AccessDenied));
    let before = keyring.times_read("google-session");

    assert_eq!(session.state(), SessionState::SignedOut);
    assert_eq!(session.state(), SessionState::SignedOut);
    assert_eq!(keyring.times_read("google-session"), before + 1);

    assert!(session.access_token().is_err());
    assert_eq!(keyring.times_read("google-session"), before + 2);
}

#[test]
fn whoever_denies_the_keyring_can_still_sign_in_again_on_purpose() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    let session = session_on(&google, &keyring);
    keyring.refuses_to_read(Some(KeyringError::AccessDenied));
    assert_eq!(session.state(), SessionState::SignedOut);

    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));

    assert!(session.access_token().is_ok());
}

#[test]
fn a_keyring_that_is_not_there_is_like_having_no_session() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::failing_with(KeyringError::NoKeyring));

    assert_eq!(
        situation_of(session.access_token()),
        Situation::SessionNeeded
    );
}

#[test]
fn a_session_google_has_revoked_is_asked_for_again() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    google.revoke_everything();
    let session = session_on(&google, &keyring);
    let drive = FakeDrive::that(Behaviour::Ordinary);

    assert_eq!(
        situation_of(create_with(&session, &drive)),
        Situation::SessionNeeded
    );

    assert_eq!(session.state(), SessionState::SignedOut);
    assert!(keyring.held().is_empty());
    assert_eq!(sign_in(&session), Ok(SessionState::SignedIn));
    assert!(create_with(&session, &drive).is_ok());
}

#[test]
fn a_session_revoked_while_rfirma_is_open_is_noticed_by_drive_and_asked_for_again() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    google.first_gives(&["ya29.revocado"]);
    let session = signed_in(&google, &Keyring::default());
    google.revoke_everything();

    let result = create_with(&session, &FakeDrive::that(Behaviour::Ordinary));

    assert_eq!(situation_of(result), Situation::SessionNeeded);
    assert_eq!(session.state(), SessionState::SignedOut);
}

#[test]
fn an_access_drive_no_longer_accepts_is_renewed_without_asking_anybody() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    google.first_gives(&["ya29.caducado"]);
    let session = signed_in(&google, &Keyring::default());

    let created = create_with(&session, &FakeDrive::that(Behaviour::Ordinary));

    assert!(created.is_ok());
    assert_eq!(google.authorizations().len(), 1);
}

#[test]
fn an_access_is_used_until_it_expires() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = signed_in(&google, &Keyring::default());

    session.access_token().expect("hay sesion");
    session.access_token().expect("hay sesion");
    assert_eq!(google.times_asked("refresh_token"), 0);

    google.access_lasts(0);
    let short = signed_in(&google, &Keyring::default());
    short.access_token().expect("hay sesion");
    assert_eq!(google.times_asked("refresh_token"), 1);
}

#[test]
fn without_a_connection_the_session_is_kept() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    let offline = offline_session(&google, &keyring);

    assert_eq!(situation_of(offline.access_token()), Situation::Unreachable);

    assert_eq!(offline.state(), SessionState::SignedIn);
    assert_eq!(keyring.held(), google.valid());
}

fn offline_session(google: &FakeGoogle, keyring: &Keyring) -> GoogleSession {
    let nobody = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("hay puerto");
        listener.local_addr().expect("tiene direccion")
    };
    let mut service = google.service();
    service.token = format!("http://{nobody}/token");
    service.revocation = format!("http://{nobody}/revoke");
    GoogleSession::with(client(), service, keyring.factory(), no_own_client())
}

#[test]
fn signing_out_revokes_the_session_and_erases_it() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    let session = signed_in(&google, &keyring);

    assert_eq!(session.sign_out(), Ok(SessionState::SignedOut));

    assert!(google.valid().is_empty());
    assert!(keyring.held().is_empty());
    assert_eq!(
        situation_of(session.access_token()),
        Situation::SessionNeeded
    );
}

#[test]
fn signing_out_erases_the_session_also_without_a_connection() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);

    let signed_out = offline_session(&google, &keyring).sign_out();

    assert_eq!(signed_out, Ok(SessionState::SignedOut));
    assert!(keyring.held().is_empty());
}

#[test]
fn a_session_that_stays_alive_in_the_keyring_is_not_called_closed() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    signed_in(&google, &keyring);
    let session = session_on(&google, &keyring);
    keyring.starts_failing_with(KeyringError::AccessDenied);

    assert_eq!(situation_of(session.sign_out()), Situation::Unexpected);
}

#[test]
fn signing_out_drops_the_sign_in_that_was_waiting() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());

    let opened = AtomicBool::new(false);

    let waiting = session.sign_in(GOODBYE, &|_| {
        opened.store(true, Ordering::SeqCst);
        session.sign_out().map(|_| ())
    });

    assert_eq!(waiting, Ok(SessionState::SignedOut));
    assert!(opened.into_inner());
}

#[test]
fn a_build_without_a_client_says_so_and_creates_nothing() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let drive = FakeDrive::that(Behaviour::Ordinary);
    for client in [GoogleClient::with("", ""), GoogleClient::with("id", " ")] {
        let session = Arc::new(GoogleSession::with(
            client,
            google.service(),
            Keyring::default().factory(),
            no_own_client(),
        ));

        assert_eq!(session.state(), SessionState::NoClient);
        assert_eq!(situation_of(sign_in(&session)), Situation::NoGoogleClient);
        assert_eq!(
            situation_of(create_with(&session, &drive)),
            Situation::NoGoogleClient
        );
    }
    assert!(google.authorizations().is_empty());
    assert!(drive.received().is_empty());
}

#[tokio::test]
async fn a_session_is_opened_used_and_closed_from_an_async_command() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    google.access_lasts(0);
    let session = signed_in(&google, &Keyring::default());

    assert!(session.access_token().is_ok());
    assert!(session.sign_out().is_ok());
}

#[test]
fn no_token_nor_secret_reaches_the_window_or_a_log() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let keyring = Keyring::default();
    let session = signed_in(&google, &keyring);
    let offline = offline_session(&google, &keyring);
    let window = [
        SessionState::NoClient,
        SessionState::SignedOut,
        SessionState::SignedIn,
        SessionState::SignedInUntilExit,
    ]
    .map(|state| serde_json::to_string(&GoogleSessionView::from(state)).expect("serializa"));
    assert_eq!(
        window,
        [
            "\"noClient\"",
            "\"signedOut\"",
            "\"signedIn\"",
            "\"signedInUntilExit\""
        ]
    );

    let told = format!(
        "{:?} {:?} {:?} {:?}",
        client(),
        session.access_token(),
        offline.access_token(),
        offline.sign_in(GOODBYE, &|url| {
            visit(url);
            Ok(())
        }),
    );

    for private in [
        TOKEN,
        REFRESH_PREFIX,
        CLIENT_SECRET,
        "4/codigo",
        "127.0.0.1",
    ] {
        assert!(!told.contains(private), "«{told}» dice {private}");
    }
}

#[test]
fn whoever_talks_nonsense_to_the_return_address_is_told_nothing() {
    let google = FakeGoogle::where_the_person(Person::Accepts);
    let session = session_on(&google, &Keyring::default());
    let answer = Mutex::new(String::new());

    let state = session.sign_in(GOODBYE, &|url| {
        let back = way_back_in(url).replace("http://", "");
        let mut nonsense = TcpStream::connect(back).expect("conecta");
        nonsense.write_all(b"hola\r\n\r\n").expect("escribe");
        let mut said = String::new();
        let _ = nonsense.read_to_string(&mut said);
        *answer.lock().unwrap() = said;
        visit(url);
        Ok(())
    });

    assert_eq!(state, Ok(SessionState::SignedIn));
    assert!(!answer.into_inner().unwrap().contains(GOODBYE));
}
