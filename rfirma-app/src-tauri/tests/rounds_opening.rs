//! Abrir una ronda con el mensaje pegado, con el adaptador HTTP de verdad contra un Drive falso y las firmas del documento escritas a mano (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;

use std::sync::Arc;

use fake_drive::{FakeDrive, GOOGLE_DATE};
use rfirma_lib::crossing::Failure;
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::domain::keyring::KeyringError;
use rfirma_lib::rounds::adapters::google::GoogleService;
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::invitation::{Invitation, LARGEST_INVITATION};
use rfirma_lib::rounds::ports::VersionReader;
use rfirma_lib::rounds::{GoogleSession, OpenRound, RoundsRoot};
use rfirma_lib::signing::adapters::memory::Memory;
use rfirma_lib::signing::domain::{DocumentSignature, DocumentSignatures, Validity};
use round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const SIX_DAYS: u64 = 6 * 24 * 60 * 60;
const NOTHING_YET: &[(usize, &str)] = &[];

/// Versiones de texto en las que cada línea `firma:<fecha>:<nombre>` es una firma y cualquier otra, un cambio a la vista.
struct ByHand;

fn signatures_in(version: &[u8]) -> Vec<DocumentSignature> {
    let text = String::from_utf8_lossy(version).into_owned();
    let mut signatures: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("firma:")?.split_once(':'))
        .map(|(date, name)| a_signature(date, name))
        .collect();
    signatures.sort_by(|one, other| one.signing_time.cmp(&other.signing_time));
    signatures
}

fn a_signature(date: &str, name: &str) -> DocumentSignature {
    DocumentSignature {
        name: name.to_owned(),
        id_number: String::new(),
        organization_identifier: None,
        organization_name: None,
        issuer: "AC".to_owned(),
        certificate_subject: String::new(),
        certificate_issuer: "CN=AC".to_owned(),
        certificate_serial_number: name.to_owned(),
        certificate_valid_from: None,
        certificate_valid_until: None,
        signature_algorithm: None,
        profile: None,
        signing_time: Some(date.to_owned()),
        validity: Validity::Valid,
        validity_reason: None,
        signing_date: None,
        closes_document: false,
        countersignatures: Vec::new(),
    }
}

impl VersionReader for ByHand {
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError> {
        Ok(DocumentSignatures::new(signatures_in(version), false))
    }

    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError> {
        let added = next.strip_prefix(previous).unwrap_or_default();
        let lines = String::from_utf8_lossy(added).lines().count();
        Ok(lines == 1 && added.starts_with(b"firma:"))
    }
}

fn signed_over(version: &[u8], date: &str, name: &str) -> Vec<u8> {
    [version, format!("firma:{date}:{name}\n").as_bytes()].concat()
}

fn the_original() -> Vec<u8> {
    signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER)
}

fn a_round() -> RoundOnDrive {
    RoundOnDrive::of(&the_original(), ORGANIZER)
}

fn opened(round: &RoundOnDrive) -> Arc<OpenRound> {
    match rounds_on(&round.drive).open(&round.link, &ByHand) {
        Ok((_, open)) => open,
        Err(error) => panic!("se abre: {error}"),
    }
}

fn failure_of(rounds: &RoundsRoot, text: &str) -> RoundError {
    rounds.open(text, &ByHand).err().expect("no se abre")
}

fn situation_of(drive: &FakeDrive, text: &str) -> Situation {
    failure_of(&rounds_on(drive), text).situation()
}

fn whose_signature(open: &OpenRound) -> Vec<(usize, &str)> {
    open.standing
        .signed
        .iter()
        .map(|signed| {
            let at = open.signed_at[signed.signer].expect("se sabe cuál es");
            (
                signed.signer,
                open.signatures.signatures()[at].name.as_str(),
            )
        })
        .collect()
}

fn signing_now(open: &OpenRound) -> Option<usize> {
    open.standing
        .signing
        .as_ref()
        .map(|reservation| reservation.signer)
}

#[test]
fn the_pasted_message_opens_the_round_as_it_was_created() {
    let round = a_round();
    let message = format!(
        "> Tenemos que firmar «{DOCUMENT}».\n>\n> {}\n> {}\n>\n> No lo reenvíes.",
        &round.link[..30],
        &round.link[30..]
    );

    let (_, open) = rounds_on(&round.drive)
        .open(&message, &ByHand)
        .unwrap_or_else(|error| panic!("se abre: {error}"));

    assert_eq!(open.invitation.document_name, DOCUMENT);
    assert_eq!(open.invitation.signers, [ORGANIZER, GUESTS[0], GUESTS[1]]);
    assert_eq!(open.standing.latest, the_original());
    assert_eq!(whose_signature(&open), NOTHING_YET);
    assert_eq!(open.signed_at, [Some(0), None, None]);
    assert_eq!(open.pending(), [1, 2]);
    assert_eq!(open.standing.free, Some(0));
    assert!(!open.has_expired());
}

#[test]
fn opening_neither_writes_anything_nor_shows_the_account() {
    let round = a_round();
    round.reserve(0, 1, &the_original(), 0);
    let before = round.drive.stored();
    let already = round.drive.received().len();

    opened(&round);

    assert_eq!(round.drive.stored(), before);
    let asked = round.drive.received().split_off(already);
    assert!(asked.iter().any(|asked| asked.path.starts_with("/session")));
    for asked in asked {
        assert_eq!(asked.authorization, None, "{}", asked.path);
        assert!(["/uc", "/session"]
            .iter()
            .any(|place| asked.path.starts_with(place)));
    }
}

#[test]
fn a_guest_opens_the_round_without_a_google_client_nor_a_session() {
    let round = a_round();
    let nobody_signed_in = GoogleSession::with(
        None,
        GoogleService::of_google(),
        Arc::new(|| Err(KeyringError::NoKeyring)),
        Arc::new(Memory::at(&Paths::under("/nonexistent"))),
    );
    let guest = RoundsRoot {
        access: Arc::new(nobody_signed_in),
        ..rounds_on(&round.drive)
    };

    assert!(guest.open(&round.link, &ByHand).is_ok());
}

#[test]
fn the_same_link_keeps_its_handle_and_shows_what_is_new() {
    let round = a_round();
    let rounds = rounds_on(&round.drive);
    let (first, before) = rounds.open(&round.link, &ByHand).expect("se abre");
    round.reserve(0, 1, &the_original(), 0);

    let message = format!("Otra vez:\n\n{}", round.link);
    let (second, _) = rounds.open(&message, &ByHand).expect("se abre");
    let another = a_round();
    let (third, _) = RoundsRoot {
        opened: rounds.opened,
        ..rounds_on(&another.drive)
    }
    .open(&another.link, &ByHand)
    .expect("se abre");

    assert_eq!(first, second);
    assert_ne!(first, third);
    assert_eq!(signing_now(&before), None);
}

#[test]
fn an_open_round_is_read_by_its_handle_and_an_unknown_handle_is_nothing() {
    let round = a_round();
    let rounds = rounds_on(&round.drive);
    let (handle, _) = rounds.open(&round.link, &ByHand).expect("se abre");
    round.reserve(0, 1, &the_original(), 0);
    rounds.open(&round.link, &ByHand).expect("se abre");

    let now = rounds.opened.get(&handle).expect("sigue abierta");

    assert_eq!(signing_now(&now), Some(1));
    assert!(rounds.opened.get("otra").is_err());
}

#[test]
fn whoever_has_signed_and_whoever_is_signing_are_told_with_the_signature_of_each() {
    let round = a_round();
    let first = signed_over(&the_original(), "2026-03-10T07", "PEÑA LUIS");
    let second = signed_over(&first, "2026-03-10T09", "RUIZ ANA");
    round.reserve(0, 2, &the_original(), 30);
    round.upload(0, &first);

    let halfway = opened(&round);
    round.reserve(1, 1, &first, 5);
    let signing = opened(&round);
    round.upload(1, &second);
    let done = opened(&round);

    assert_eq!(whose_signature(&halfway), [(2, "PEÑA LUIS")]);
    assert_eq!(halfway.standing.free, Some(1));
    assert_eq!(signing_now(&signing), Some(1));
    assert_eq!(whose_signature(&done), [(2, "PEÑA LUIS"), (1, "RUIZ ANA")]);
    assert_eq!(done.signed_at, [Some(1), Some(2), Some(0)]);
    assert!(done.pending().is_empty());
    assert_eq!(done.standing.latest, second);
}

#[test]
fn a_version_that_does_not_extend_the_last_one_or_changes_what_is_seen_does_not_count() {
    let changed = [
        &the_original()[..],
        b"otro importe\nfirma:2026-03-10T09:ANA\n",
    ]
    .concat();
    let cut = b"%PDF-1.7 otro contrato\nfirma:2026-03-10T09:ANA\n".to_vec();
    let one = signed_over(&the_original(), "2026-03-10T09", "ANA");
    let two = signed_over(&one, "2026-03-10T09", "ANA");
    for version in [changed, cut, two, the_original(), b"cancelado".to_vec()] {
        let round = a_round();
        round.reserve(0, 1, &the_original(), 5);
        round.upload(0, &version);

        let open = opened(&round);

        let shown = String::from_utf8_lossy(&version).into_owned();
        assert_eq!(whose_signature(&open), NOTHING_YET, "{shown}");
        assert_eq!(open.standing.latest, the_original(), "{shown}");
        assert_eq!(open.standing.free, Some(1), "{shown}");
    }
}

#[test]
fn what_cannot_be_read_does_not_stop_the_round() {
    let round = a_round();
    let huge = vec![b'x'; 200 * 1024];
    round.drive.burn(&round.turn(0).reservation.id);
    round
        .drive
        .write(&round.turn(1).reservation.id, b"basura".to_vec());
    round.drive.write(&round.turn(2).reservation.id, huge);
    round.write(&round.turn(3).reservation.id, b"{\"signer\":9}");
    round.reserve(4, 2, &the_original(), 5);

    let open = opened(&round);

    assert_eq!(signing_now(&open), Some(2));
}

#[test]
fn a_reservation_that_drive_shows_late_is_waited_for() {
    let round = a_round();
    round.reserve(0, 1, &the_original(), 5);
    round.drive.show_late(&round.turn(0).reservation.id, 3);

    assert_eq!(signing_now(&opened(&round)), Some(1));

    round.drive.show_late(&round.turn(0).reservation.id, 100);
    assert_eq!(
        situation_of(&round.drive, &round.link),
        Situation::Unreachable
    );
}

#[test]
fn the_hour_is_the_one_google_says() {
    let round = a_round();
    round.reserve(0, 1, &the_original(), 0);

    round.drive.set_the_clock(GOOGLE_DATE + 660);
    let still = opened(&round);
    round.drive.set_the_clock(GOOGLE_DATE + 661);
    let abandoned = opened(&round);
    round.drive.set_the_clock(GOOGLE_DATE + SIX_DAYS);
    let last_day = opened(&round);
    round.drive.set_the_clock(GOOGLE_DATE + SIX_DAYS + 86_400);
    let over = opened(&round);

    assert_eq!(signing_now(&still), Some(1));
    assert_eq!(signing_now(&abandoned), None);
    assert_eq!(abandoned.standing.free, Some(1));
    assert!(!last_day.has_expired());
    assert!(over.has_expired());
}

#[test]
fn a_wrong_link_and_a_cancelled_round_are_told_alike_and_no_connection_is_not() {
    let round = a_round();
    let (start, key) = round.link.split_once('#').expect("lleva clave");
    let other = a_round();
    let other_key = other.link.split_once('#').expect("lleva clave").1;
    let unknown = format!("rfirma://ronda/1fakeQueNoExisteEnNingunSitio#{key}");
    let of_another_key = format!("{start}#{other_key}");

    assert_eq!(situation_of(&round.drive, &unknown), Situation::LinkGone);
    assert_eq!(
        situation_of(&round.drive, &of_another_key),
        Situation::LinkGone
    );
    assert_eq!(situation_of(&round.drive, "Hola"), Situation::LinkMissing);
    assert_eq!(situation_of(&round.drive, start), Situation::LinkCut);

    round.drive.delete_everything();
    assert_eq!(situation_of(&round.drive, &round.link), Situation::LinkGone);

    assert_eq!(
        failure_of(&nobody_answers(), &round.link).situation(),
        Situation::Unreachable
    );
}

fn nobody_answers() -> RoundsRoot {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("hay puerto");
    let gone = listener.local_addr().expect("tiene direccion");
    let mut rounds = rounds_on(&a_round().drive);
    rounds.drive.api = format!("http://{gone}");
    rounds.drive.download = format!("http://{gone}/uc");
    rounds
}

fn with_an_upload_url(mut invitation: Invitation, url: &str) -> Vec<u8> {
    invitation.turns[0].reservation.upload_url = url.to_owned();
    serde_json::to_vec(&invitation).expect("se escribe")
}

#[test]
fn an_invitation_that_is_not_admitted_is_rejected_without_asking_anything_to_its_urls() {
    let round = a_round();
    let elsewhere = a_round();
    let their_url = elsewhere.turn(0).reservation.upload_url;
    let already = elsewhere.drive.received().len();
    let good = round.invitation();
    let mut original_gone = good.clone();
    original_gone.sha256 = "0".repeat(64);
    let mut too_many = good.clone();
    too_many.signers = vec!["Ana".to_owned(); 11];
    let padded = [
        serde_json::to_vec(&good).expect("se escribe"),
        vec![b' '; LARGEST_INVITATION],
    ]
    .concat();
    let far_larger = vec![b' '; 2 * LARGEST_INVITATION];
    let rejected = [
        with_an_upload_url(good.clone(), &their_url),
        with_an_upload_url(good.clone(), "file:///etc/passwd"),
        serde_json::to_vec(&original_gone).expect("se escribe"),
        serde_json::to_vec(&too_many).expect("se escribe"),
        padded,
        far_larger,
        b"no es JSON".to_vec(),
    ];

    for content in rejected {
        round.replace_the_invitation(&content);
        assert_eq!(situation_of(&round.drive, &round.link), Situation::LinkGone);
    }

    assert_eq!(elsewhere.drive.received().len(), already);
    assert!(!round
        .drive
        .received()
        .iter()
        .any(|asked| asked.path.starts_with("/session")));
}

#[tokio::test]
async fn a_round_is_opened_from_an_async_command() {
    let round = a_round();

    assert!(rounds_on(&round.drive).open(&round.link, &ByHand).is_ok());
}

#[test]
fn what_goes_wrong_never_tells_the_link_the_names_or_an_address() {
    let round = a_round();
    let (start, key) = round.link.split_once('#').expect("lleva clave");
    let id = start
        .rsplit('/')
        .next()
        .expect("lleva identificador")
        .to_owned();
    let rounds = rounds_on(&round.drive);
    let mut failures = vec![
        failure_of(&rounds, start),
        failure_of(&rounds, &format!("Ana Ruiz {start}#{}", &key[..10])),
        failure_of(&nobody_answers(), &round.link),
    ];
    round.replace_the_invitation(br#"{"version":"Ana Ruiz","documentName":"http://x"}"#);
    failures.push(failure_of(&rounds, &round.link));
    round.drive.delete_everything();
    failures.push(failure_of(&rounds, &round.link));

    for failure in failures {
        let told = format!("{failure} {failure:?} {:?}", Failure::from(failure.clone()));
        for private in [
            "http",
            "127.0.0.1",
            "rfirma:",
            &id,
            &key[..10],
            "Ana",
            "Contrato",
        ] {
            assert!(!told.contains(private), "«{told}» dice {private}");
        }
    }
}
