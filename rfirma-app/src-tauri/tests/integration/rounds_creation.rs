//! Crear una ronda de firmas con el adaptador HTTP de verdad contra un Drive falso (grada B, ADR-0014).

use crate::support::fake_drive;
use crate::support::round_memory;
use std::sync::{Arc, Mutex};

use fake_drive::{Behaviour, FakeDrive, GOOGLE_DATE, TOKEN};
use rfirma_lib::rounds::domain::access::AccessToken;
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::invitation::Invitation;
use rfirma_lib::rounds::domain::key::RoundKey;
use rfirma_lib::rounds::domain::round::{CreatedRound, NewRound, Progress};
use rfirma_lib::rounds::ports::DriveAccess;
use rfirma_lib::rounds::{OpenRounds, RoundsRoot};
use round_memory::nothing_remembered;

const DOCUMENT: &str = "Contrato de alquiler.pdf";
const ORGANIZER: &str = "GIL LOPEZ MARTA";
const GUESTS: [&str; 2] = ["Ana Ruiz", "Luis Peña"];
const PDF: &[u8] = b"%PDF-1.7 el contrato, ya firmado por Marta";
const SEVEN_DAYS: u64 = 604_800;

struct SignedIn(&'static str);

impl DriveAccess for SignedIn {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        Ok(AccessToken::new(self.0))
    }
}

struct NobodySignedIn;

impl DriveAccess for NobodySignedIn {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        Err(RoundError::new(Situation::SessionNeeded, "sin sesion"))
    }
}

fn rounds_on(drive: &FakeDrive) -> RoundsRoot {
    RoundsRoot {
        access: Arc::new(SignedIn(TOKEN)),
        drive: drive.service(),
        opened: OpenRounds::default(),
        remembered: nothing_remembered(),
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn create_on(drive: &FakeDrive) -> Result<CreatedRound, RoundError> {
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&GUESTS))?;
    rounds_on(drive).create(&round, &|_| {})
}

/// La invitación y la clave, tal como las encuentra quien recibe el enlace.
fn behind(link: &str, drive: &FakeDrive) -> (Invitation, RoundKey) {
    let (id, key) = link
        .strip_prefix("rfirma://ronda/")
        .and_then(|rest| rest.split_once('#'))
        .expect("el enlace lleva la invitacion y la clave");
    let key = RoundKey::from_text(key).expect("la clave son 128 bits en base64url");
    let invitation = key
        .decrypt(&drive.content_of(id))
        .expect("la clave del enlace abre la invitacion");
    let invitation = serde_json::from_slice(&invitation).expect("la invitacion es JSON");
    (invitation, key)
}

fn situation_of(result: Result<CreatedRound, RoundError>) -> Situation {
    result.expect_err("no se crea").situation()
}

#[test]
fn the_link_leads_to_everything_needed_to_sign() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    let created = create_on(&drive).expect("la ronda se crea");

    assert_eq!(created.expires_at, GOOGLE_DATE + SEVEN_DAYS);
    let (invitation, key) = behind(&created.link.to_string(), &drive);
    assert_eq!(invitation.version, 1);
    assert_eq!(invitation.document_name, DOCUMENT);
    assert_eq!(
        invitation.sha256,
        "5468d8749d0a6249892ff88be1b7133032a14f36f4bd1f008f26aac9f6db81f3"
    );
    assert_eq!(
        invitation.signers,
        names(&[ORGANIZER, GUESTS[0], GUESTS[1]])
    );
    assert_eq!(invitation.organizer, Some(0));
    assert_eq!(invitation.created_at, GOOGLE_DATE);
    assert_eq!(invitation.reservation_seconds, 600);
    assert_eq!(
        key.decrypt(&drive.content_of(&invitation.original)),
        Some(PDF.to_vec())
    );
}

#[test]
fn there_are_four_empty_pairs_per_guest_each_with_its_own_upload_url() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    let created = create_on(&drive).expect("la ronda se crea");

    let (invitation, _) = behind(&created.link.to_string(), &drive);
    assert_eq!(invitation.turns.len(), 8);
    let work_files: Vec<_> = invitation
        .turns
        .iter()
        .flat_map(|turn| [&turn.reservation, &turn.signature])
        .collect();
    for file in &work_files {
        assert_eq!(drive.content_of(&file.id), b"RFIRMA-EMPTY\n");
        assert!(file
            .upload_url
            .ends_with(&format!("/session?id={}", file.id)));
    }
    let mut ids: Vec<_> = work_files.iter().map(|file| &file.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 16, "ningun fichero se reparte dos veces");

    let stored = drive.stored();
    let [folder] = &stored
        .iter()
        .filter(|stored| stored.is_a_folder)
        .collect::<Vec<_>>()[..]
    else {
        panic!("una sola carpeta");
    };
    assert_eq!(drive.files().len(), 16 + 2);
    assert!(drive
        .files()
        .iter()
        .all(|file| file.parent.as_ref() == Some(&folder.id)));
}

#[test]
fn without_the_key_nothing_in_drive_can_be_read_and_no_name_tells_anything() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    let created = create_on(&drive).expect("la ronda se crea");

    let link = created.link.to_string();
    let secret = link.split_once('#').expect("lleva la clave").1;
    let telling: Vec<&str> = [
        "Contrato", "alquiler", ORGANIZER, "MARTA", GUESTS[0], GUESTS[1], "%PDF", secret,
    ]
    .into_iter()
    .collect();
    let another_key = RoundKey::generated().expect("hay aleatoriedad");
    for stored in drive.stored() {
        let seen = String::from_utf8_lossy(&stored.content).into_owned();
        for word in &telling {
            assert!(!stored.name.contains(word), "{} dice {word}", stored.name);
            assert!(!seen.contains(word), "{} enseña {word}", stored.name);
        }
        assert_eq!(another_key.decrypt(&stored.content), None);
        let is_encrypted = seen.starts_with("age-encryption.org/v1");
        assert!(stored.is_a_folder || is_encrypted || stored.content == b"RFIRMA-EMPTY\n");
    }
    for asked in drive.received() {
        assert!(!asked.path.contains(secret), "la clave no se sube nunca");
    }
}

#[test]
fn the_account_is_never_shown_when_reading_by_link() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    create_on(&drive).expect("la ronda se crea");

    let by_link: Vec<_> = drive
        .received()
        .into_iter()
        .filter(|asked| asked.path.starts_with("/uc"))
        .collect();
    assert!(!by_link.is_empty(), "se comprueba que se lee sin cuenta");
    assert!(by_link.iter().all(|asked| asked.authorization.is_none()));
}

#[test]
fn an_account_that_forbids_link_sharing_is_told_before_the_contract_is_uploaded() {
    for behaviour in [Behaviour::ForbidsThePermission, Behaviour::AsksToSignIn] {
        let drive = FakeDrive::that(behaviour);

        let result = create_on(&drive);

        assert_eq!(
            situation_of(result),
            Situation::LinkSharingForbidden,
            "{behaviour:?}"
        );
        assert_eq!(drive.stored(), [], "{behaviour:?}: se borra la carpeta");
        let uploads = drive
            .received()
            .iter()
            .filter(|asked| asked.path.starts_with("/upload"))
            .count();
        assert!(uploads <= 1, "{behaviour:?}: solo el fichero vacio");
    }
}

#[test]
fn a_creation_that_breaks_halfway_gives_no_link_and_is_deleted() {
    for files in [0, 1, 9, 16, 17] {
        let drive = FakeDrive::that(Behaviour::BreaksAfter(files));

        let result = create_on(&drive);

        assert_eq!(
            situation_of(result),
            Situation::Unreachable,
            "tras {files} ficheros"
        );
        assert_eq!(drive.stored(), [], "tras {files} ficheros");
    }
}

#[test]
fn only_the_original_goes_in_a_resumable_upload_that_does_not_show_the_account() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    create_on(&drive).expect("la ronda se crea");

    let received = drive.received();
    let announced = received
        .iter()
        .filter(|asked| asked.path == "/upload/drive/v3/files?uploadType=resumable")
        .count();
    let uploaded: Vec<_> = received
        .iter()
        .filter(|asked| asked.method == "PUT" && asked.path.starts_with("/new-file?session="))
        .collect();
    assert_eq!((announced, uploaded.len()), (1, 1));
    assert_eq!(uploaded[0].authorization, None);
}

#[test]
fn an_original_that_does_not_arrive_leaves_nothing_and_can_be_shared_again() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    drive.loses_the_next_original();

    let result = create_on(&drive);

    assert_eq!(situation_of(result), Situation::Unreachable);
    assert_eq!(drive.stored(), []);
    let created = create_on(&drive).expect("a la segunda se crea");
    let (invitation, key) = behind(&created.link.to_string(), &drive);
    assert_eq!(
        key.decrypt(&drive.content_of(&invitation.original)),
        Some(PDF.to_vec())
    );
}

#[test]
fn what_cannot_be_deleted_is_told() {
    let drive = FakeDrive::that(Behaviour::BreaksForGoodAfter(5));

    let error = create_on(&drive).expect_err("no se crea");

    assert_eq!(error.situation(), Situation::Unreachable);
    assert!(error.detail().contains("la carpeta sigue en Drive"));
}

#[test]
fn a_busy_drive_is_asked_again() {
    let drive = FakeDrive::that(Behaviour::IsBusyTheFirstTime);

    let created = create_on(&drive).expect("la ronda se crea");

    let (invitation, _) = behind(&created.link.to_string(), &drive);
    assert_eq!(invitation.turns.len(), 8);
}

#[test]
fn the_progress_goes_step_by_step_to_the_end() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let seen = Mutex::new(Vec::new());
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&GUESTS)).expect("cabe");

    rounds_on(&drive)
        .create(&round, &|progress| seen.lock().unwrap().push(progress))
        .expect("la ronda se crea");

    let expected: Vec<_> = (0..=18).map(|done| Progress { done, total: 18 }).collect();
    assert_eq!(*seen.lock().unwrap(), expected);
}

#[test]
fn ten_signers_and_twenty_five_megabytes_fit_and_one_more_does_not() {
    let nine = vec!["Ana Ruiz".to_owned(); 9];
    let ten = vec!["Ana Ruiz".to_owned(); 10];
    let largest = vec![b'x'; 25 * 1024 * 1024];
    let larger = vec![b'x'; 25 * 1024 * 1024 + 1];
    let refusal = |pdf, guests: &[String]| {
        NewRound::of(pdf, DOCUMENT, Some(ORGANIZER), guests)
            .err()
            .map(|error| error.situation())
    };

    assert_eq!(refusal(&largest, &nine), None);
    assert_eq!(refusal(PDF, &ten), Some(Situation::TooManySigners));
    assert_eq!(refusal(&larger, &nine), Some(Situation::DocumentTooLarge));
}

#[test]
fn a_round_needs_somebody_else_and_blank_names_are_nobody() {
    let nobody = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&["", "  "]));
    let somebody = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&[" Ana Ruiz ", ""]));

    assert_eq!(
        nobody.err().map(|error| error.situation()),
        Some(Situation::NobodyInvited)
    );
    assert_eq!(
        somebody.expect("hay una invitada").signers(),
        names(&[ORGANIZER, "Ana Ruiz"])
    );
}

#[test]
fn a_name_too_long_is_cut_so_that_the_link_still_opens() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &["ñ".repeat(1001)]).expect("cabe");

    let created = rounds_on(&drive)
        .create(&round, &|_| {})
        .expect("la ronda se crea");

    let (invitation, _) = behind(&created.link.to_string(), &drive);
    let written = serde_json::to_vec(&invitation).expect("se escribe");
    let origin = drive.service().upload_origin().to_owned();
    let read = Invitation::read(&written, &origin).expect("quien recibe el enlace la lee");
    assert_eq!(read.signers[1], "ñ".repeat(1000));
}

#[test]
fn without_a_session_nothing_is_asked_to_drive() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let rounds = RoundsRoot {
        access: Arc::new(NobodySignedIn),
        ..rounds_on(&drive)
    };
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&GUESTS)).expect("cabe");

    let result = rounds.create(&round, &|_| {});

    assert_eq!(situation_of(result), Situation::SessionNeeded);
    assert!(drive.received().is_empty());
}

#[test]
fn a_session_google_no_longer_accepts_is_asked_for_again() {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let rounds = RoundsRoot {
        access: Arc::new(SignedIn("caducado")),
        ..rounds_on(&drive)
    };
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&GUESTS)).expect("cabe");

    assert_eq!(
        situation_of(rounds.create(&round, &|_| {})),
        Situation::SessionNeeded
    );
}

#[tokio::test]
async fn a_round_is_created_from_an_async_command() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    assert!(create_on(&drive).is_ok());
}

#[test]
fn what_goes_wrong_never_tells_the_link_the_names_or_an_address() {
    let gone = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("hay puerto");
        listener.local_addr().expect("tiene direccion").to_string()
    };
    let mut service = FakeDrive::that(Behaviour::Ordinary).service();
    service.api = format!("http://{gone}");
    let nobody_answers = RoundsRoot {
        access: Arc::new(SignedIn(TOKEN)),
        drive: service,
        opened: OpenRounds::default(),
        remembered: nothing_remembered(),
    };
    let round = NewRound::of(PDF, DOCUMENT, Some(ORGANIZER), &names(&GUESTS)).expect("cabe");
    let failures = [
        nobody_answers.create(&round, &|_| {}),
        create_on(&FakeDrive::that(Behaviour::BreaksForGoodAfter(3))),
        create_on(&FakeDrive::that(Behaviour::AsksToSignIn)),
    ];

    for failure in failures {
        let told = format!("{:?}", failure.expect_err("no se crea"));
        for private in [
            "http",
            "127.0.0.1",
            "1fake",
            "Contrato",
            "GIL",
            "Ana",
            TOKEN,
        ] {
            assert!(!told.contains(private), "«{told}» dice {private}");
        }
    }
}

#[test]
fn neither_the_round_nor_the_access_show_their_secrets_when_debugged() {
    let drive = FakeDrive::that(Behaviour::Ordinary);

    let created = create_on(&drive).expect("la ronda se crea");

    let link = created.link.to_string();
    let secret = link.split_once('#').expect("lleva la clave").1;
    assert!(!format!("{created:?}").contains(secret));
    assert!(!format!("{:?}", AccessToken::new(TOKEN)).contains(TOKEN));
}
