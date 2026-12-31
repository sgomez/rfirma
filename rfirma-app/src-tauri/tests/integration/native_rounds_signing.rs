//! Prueba de grada C de firmar en una ronda como revisión incremental, con recuadro visible y con una tarjeta: el PIN se pide con el turno tomado (ADR-0014).

use std::sync::Arc;

use crate::support::fake_drive::Collision;
use fake_pkcs11::FakeCard;
use rfirma_lib::crossing::Failure;
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::adapters::pkcs11;
use rfirma_lib::identity::domain::certificate::TokenCertificate;
use rfirma_lib::identity::domain::holder::holder_of;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::identity::domain::store::Store;
use rfirma_lib::identity::ports::{SecretPromptError, SecretPromptRequest, SecretPrompter};
use rfirma_lib::rounds::adapters::versions::BridgeVersions;
use rfirma_lib::rounds::{participant_of, OpenRound, Outcome, Participant};
use rfirma_lib::signing::domain::document_signatures::Validity;
use rfirma_lib::signing::domain::{SigningChoice, VisibleContent};
use rfirma_lib::Roots;

use crate::support::native_cycle::{
    a_config_of, certificate_labelled, signing_certificate, ACTIVE_EC, PIN,
};
use crate::support::revisions::{a_long_pdf, signed_by, the_isolate};
use crate::support::round_on_drive::{rounds_on, RoundOnDrive, GUESTS};

const EXPIRED: &str = "FNMT-CADUCADO-99999999R";
const REVOKED: &str = "FNMT-REVOCADO-99999999R";

/// El diálogo del PIN: contesta lo que se le diga y apunta quién tenía el turno al salir.
struct Prompter {
    answer: Option<&'static str>,
    round: Arc<RoundOnDrive>,
}

impl SecretPrompter for Prompter {
    fn prompt_secret(
        &self,
        _request: &SecretPromptRequest,
    ) -> Result<ProtectedSecret, SecretPromptError> {
        let signing = opened(&self.round).standing.signing.is_some();
        assert!(signing, "el PIN se pide sin haber tomado el turno");
        let answer = self.answer.map(ProtectedSecret::from_str);
        answer.ok_or(SecretPromptError::Cancelled)
    }
}

fn opened(round: &RoundOnDrive) -> Arc<OpenRound> {
    let rounds = rounds_on(&round.drive);
    let opened = rounds.open(&round.link, &BridgeVersions(&the_isolate()));
    opened
        .map(|(_, open)| open)
        .unwrap_or_else(|error| panic!("se abre: {error}"))
}

fn a_round() -> (Arc<RoundOnDrive>, Vec<u8>) {
    a_round_with(&GUESTS)
}

fn a_round_with(guests: &[&str]) -> (Arc<RoundOnDrive>, Vec<u8>) {
    let organizer = signing_certificate();
    let choice = SigningChoice::for_the_site(false);
    let original = signed_by(&organizer, &a_long_pdf(), &choice, true);
    let (name, _) = holder_of(organizer.subject().as_deref());
    let round = RoundOnDrive::with_guests(&original, &name, guests);
    (Arc::new(round), original)
}

fn an_rfirma(
    round: &Arc<RoundOnDrive>,
    answer: Option<&'static str>,
) -> (tempfile::TempDir, Roots) {
    let home = tempfile::tempdir().expect("hay directorio temporal");
    let mut roots = rfirma_lib::roots(Paths::under(home.path()));
    roots.signing.prompter = Arc::new(Prompter {
        answer,
        round: Arc::clone(round),
    });
    roots.rounds = rounds_on(&round.drive);
    (home, roots)
}

fn signs(
    roots: &Roots,
    round: &RoundOnDrive,
    certificate: &TokenCertificate,
    signer: usize,
    choice: &SigningChoice,
) -> Result<Outcome, Failure> {
    let versions = BridgeVersions(&roots.signing.isolate);
    let (id, _) = roots.rounds.open(&round.link, &versions)?;
    roots.rounds.sign(
        &id,
        &versions,
        &|round| participant_of(round, Some(certificate), Some(signer), None),
        &|_| {},
        &|version| {
            let signer = roots.identity.signer();
            roots
                .signing
                .signed_as_incremental_revision(version, certificate, choice, &signer)
        },
    )
}

fn visible() -> SigningChoice {
    SigningChoice {
        placement: a_config_of("", None).placement,
        content: Some(VisibleContent::Complete),
        signed_at: "10/03/2026 10:00".to_owned(),
        ..SigningChoice::for_the_site(false)
    }
}

fn signing_certificate_on(card: &FakeCard) -> TokenCertificate {
    pkcs11::list_certificates_across(&[Store::module(card.module())])
        .expect("la tarjeta falsa deberia listarse")
        .into_iter()
        .find(|certificate| certificate.reference().label() == "CertFirmaDigital")
        .expect("lleva el certificado de firma")
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn the_first_signature_of_a_document_nobody_had_signed_counts_and_is_saved() {
    let original = a_long_pdf();
    let round = Arc::new(RoundOnDrive::without_the_organizer(&original, &GUESTS[..1]));
    let card = FakeCard::new().expect("la tarjeta falsa deberia montarse");
    let (_home, guest) = an_rfirma(&round, Some(FakeCard::PIN));

    let outcome = signs(
        &guest,
        &round,
        &signing_certificate_on(&card),
        0,
        &visible(),
    );

    assert_eq!(outcome, Ok(Outcome::Signed));
    let pdf = saved_by_another_computer(&round);
    assert!(pdf.starts_with(&original));
    assert!(pdf.len() > original.len());
    let done = opened(&round);
    assert!(done.standing.latest == pdf);
    assert_eq!(done.signed_at, [Some(0)]);
    assert_eq!(done.signatures.count(), 1);
    assert_ne!(done.signatures.signatures()[0].validity, Validity::Invalid);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_visible_signature_and_one_of_a_card_count_one_over_the_other() {
    let (round, original) = a_round();
    let card = FakeCard::new().expect("la tarjeta falsa deberia montarse");
    let on_the_card = signing_certificate_on(&card);

    let (_home, with_the_token) = an_rfirma(&round, Some(PIN));
    let first = signs(
        &with_the_token,
        &round,
        &certificate_labelled(EXPIRED),
        1,
        &visible(),
    );
    let (_home, with_the_card) = an_rfirma(&round, Some(FakeCard::PIN));
    let invisible = SigningChoice::for_the_site(false);
    let second = signs(&with_the_card, &round, &on_the_card, 2, &invisible);

    assert_eq!(first, Ok(Outcome::Signed));
    assert_eq!(second, Ok(Outcome::Signed));
    let done = opened(&round);
    assert!(done.pending().is_empty());
    assert!(done.standing.latest.starts_with(&original));
    assert_eq!(done.signatures.count(), 3);
    for signature in done.signatures.signatures() {
        assert_ne!(signature.validity, Validity::Invalid);
    }
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn closing_the_pin_leaves_the_turn_free() {
    let (round, original) = a_round();
    let (_home, roots) = an_rfirma(&round, None);

    let outcome = signs(
        &roots,
        &round,
        &certificate_labelled(EXPIRED),
        1,
        &visible(),
    );

    assert_eq!(
        outcome.expect_err("se ha cerrado").situation,
        "userCancelled"
    );
    let after = opened(&round);
    assert!(after.standing.signing.is_none());
    assert!(after.standing.latest == original);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn the_stamp_is_previewed_over_the_version_without_taking_the_turn_nor_the_pin() {
    let (round, original) = a_round();
    let (_home, roots) = an_rfirma(&round, None);

    let previewed = roots
        .signing
        .previewed(&original, &certificate_labelled(EXPIRED), &visible())
        .expect("se compone");

    assert!(previewed.starts_with(b"%PDF"));
    assert!(previewed.len() > original.len());
    assert!(opened(&round).standing.latest == original);
}

/// Insiste como quien pulsa «Firmar» hasta que se le dice que ha firmado, y entonces su firma tiene que estar.
fn insists(round: &Arc<RoundOnDrive>, certificate: &TokenCertificate, signer: usize) {
    let (_home, roots) = an_rfirma(round, Some(PIN));
    loop {
        let outcome = signs(&roots, round, certificate, signer, &visible())
            .unwrap_or_else(|failure| panic!("{signer}: {failure:?}"));
        if outcome == Outcome::Signed {
            let truth = participant_of(&opened(round), Some(certificate), None, None);
            assert_eq!(truth, Participant::AlreadySigned(signer), "se le miente");
            return;
        }
    }
}

/// Lo que guardaría ese equipo, que abre la ronda por su cuenta.
fn saved_by_another_computer(round: &Arc<RoundOnDrive>) -> Vec<u8> {
    let (_home, roots) = an_rfirma(round, None);
    let versions = BridgeVersions(&roots.signing.isolate);
    let saved: Result<_, Failure> = roots
        .rounds
        .open(&round.link, &versions)
        .map_err(Failure::from)
        .and_then(|(id, _)| {
            let bytes = |_: &str, pdf: &[u8]| Ok(pdf.to_vec());
            roots.rounds.save_signed_by_all(&id, &versions, bytes)
        });
    saved.unwrap_or_else(|failure| panic!("se guarda: {failure:?}"))
}

/// Tres invitados chocan al reservar y el PDF final lleva una firma de cada persona, y nada más.
fn everyone_ends_up_in_the_final_pdf_when_reservations(collision: Collision) {
    let guests = [EXPIRED, REVOKED, ACTIVE_EC];
    let (round, original) = a_round_with(&["Ana Ruiz", "Luis Peña", "Eva Gil"]);
    for (turn, writers) in [
        (0, 3),
        (1, if collision == Collision::Burn { 3 } else { 2 }),
    ] {
        let contested = round.turn(turn).reservation.id;
        round.drive.collide_on(&contested, collision, writers);
    }
    let certificates = guests.map(certificate_labelled);

    std::thread::scope(|scope| {
        for (guest, certificate) in certificates.iter().enumerate() {
            let round = &round;
            scope.spawn(move || insists(round, certificate, guest + 1));
        }
    });

    let pdf = saved_by_another_computer(&round);
    for _ in &guests {
        assert!(saved_by_another_computer(&round) == pdf, "no es el mismo");
    }
    assert!(pdf.starts_with(&original));
    let done = opened(&round);
    assert!(done.standing.latest == pdf);
    let signatures = done.signatures.signatures();
    assert_eq!(signatures.len(), 4, "una por persona y ninguna más");
    let mut places: Vec<_> = done.signed_at.iter().flatten().copied().collect();
    let validities: Vec<_> = places.iter().map(|at| signatures[*at].validity).collect();
    let (valid, expired) = (Validity::Valid, Validity::Expired);
    assert_eq!(validities, [valid, expired, valid, valid]);
    places.sort_unstable();
    assert_eq!(places, [0, 1, 2, 3], "cada persona tiene la suya");
    for (guest, certificate) in certificates.iter().enumerate() {
        let whose = participant_of(&done, Some(certificate), None, None);
        assert_eq!(whose, Participant::AlreadySigned(guest + 1));
    }
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn everyone_ends_up_in_the_final_pdf_when_the_winner_is_told_it_lost() {
    everyone_ends_up_in_the_final_pdf_when_reservations(Collision::Win);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn everyone_ends_up_in_the_final_pdf_when_a_collision_wastes_the_turn() {
    everyone_ends_up_in_the_final_pdf_when_reservations(Collision::Burn);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn everyone_ends_up_in_the_final_pdf_when_the_reservation_shows_up_late() {
    everyone_ends_up_in_the_final_pdf_when_reservations(Collision::Late);
}
