//! Prueba de grada C de firmar en una ronda como revisión incremental, con recuadro visible y con una tarjeta: el PIN se pide con el turno tomado (ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "native_cycle/revisions.rs"]
mod revisions;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;
#[path = "native_cycle/support.rs"]
mod support;

use std::sync::Arc;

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
use rfirma_lib::rounds::{participant_of, OpenRound, Outcome};
use rfirma_lib::signing::domain::document_signatures::Validity;
use rfirma_lib::signing::domain::{SigningChoice, VisibleContent};
use rfirma_lib::Roots;

use revisions::{a_long_pdf, signed_by, the_isolate};
use round_on_drive::{rounds_on, RoundOnDrive};
use support::{a_config_of, certificate_labelled, signing_certificate, PIN};

const EXPIRED: &str = "FNMT-CADUCADO-99999999R";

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
    let organizer = signing_certificate();
    let choice = SigningChoice::for_the_site(false);
    let original = signed_by(&organizer, &a_long_pdf(), &choice, true);
    let (name, _) = holder_of(organizer.subject().as_deref());
    (Arc::new(RoundOnDrive::of(&original, &name)), original)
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
        &|round| participant_of(round, certificate, Some(signer)),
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

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_visible_signature_and_one_of_a_card_count_one_over_the_other() {
    let (round, original) = a_round();
    let card = FakeCard::new().expect("la tarjeta falsa deberia montarse");
    let on_the_card = pkcs11::list_certificates_across(&[Store::module(card.module())])
        .expect("la tarjeta falsa deberia listarse")
        .into_iter()
        .find(|certificate| certificate.reference().label() == "CertFirmaDigital")
        .expect("lleva el certificado de firma");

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
