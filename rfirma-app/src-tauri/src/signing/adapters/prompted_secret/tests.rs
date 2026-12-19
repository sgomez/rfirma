use std::cell::RefCell;

use super::{
    secret_for_the_batch, secret_for_the_batch_over, sign_on_token_with_prompter,
    signed_on_the_token,
};
use crate::documents::domain::document::Document;
use crate::identity::application::tests::{a_certificate, a_usable_certificate};
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::{CertificateRef, TokenCertificate};
use crate::identity::domain::error::{Situation, TokenError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::{PinWarning, StoreSecret};
use crate::identity::ports::OriginWindow;
use crate::signing::adapters::gtk_prompter::{MockSecretPrompter, PreconfiguredSecretPrompter};
use crate::signing::application::session::{begin, DocumentToSign, SigningSession};
use crate::signing::application::tests::{
    an_order, ABridgeThatSigns, AnIsolateWith, DocumentsInMemory,
};
use crate::signing::domain::Language;
use crate::signing::ports::Signer;

/// Abre un ciclo de firma local sobre ese certificado, listo para `sign_on_token_with_prompter`.
fn a_session_with_open_cycle(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
) -> SigningSession {
    let order = an_order();
    let files = DocumentsInMemory::default().with(&order.document, b"%PDF-1.7 contenido");
    let session = SigningSession::default();
    let bridge = ABridgeThatSigns::default();
    begin(
        &files,
        DocumentToSign {
            handle: order.document.clone(),
            document: Document::opened(order.document.clone()),
        },
        certificate,
        &order.choice().expect("el recuadro cabe"),
        signer,
        &AnIsolateWith(&bridge),
        &session,
    )
    .expect("la prefirma abre el ciclo");
    session
}

/// Un token que pide el PIN en pantalla y solo acepta `1234`.
struct ATokenThatAcceptsOnly1234;

impl Signer for ATokenThatAcceptsOnly1234 {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::TypedOnScreen)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        _data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        unreachable!("pedir el secreto del lote no firma nada")
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        if secret.as_bytes() == b"1234" {
            return Ok(());
        }
        Err(TokenError::new(Situation::IncorrectPin, "PIN incorrecto"))
    }
}

#[test]
fn sign_on_token_with_prompter_requires_an_open_cycle() {
    use crate::identity::application::tests::NoToken;

    let session = SigningSession::default();
    let prompter = PreconfiguredSecretPrompter::new("1234");
    let error = sign_on_token_with_prompter(
        &NoToken,
        &session,
        &prompter,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect_err("no hay ciclo abierto");
    assert_eq!(error.situation, "unknown");
}

#[test]
fn the_batch_secret_is_asked_over_the_site_window() {
    let prompter = MockSecretPrompter::with_secrets(&["1234"]);

    secret_for_the_batch(
        &ATokenThatAcceptsOnly1234,
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str(""),
    )
    .expect("el PIN es el bueno");

    assert_eq!(
        prompter.recorded_requests()[0].origin_window,
        Some(OriginWindow::Site)
    );
}

#[test]
fn the_secret_of_a_mass_signing_is_asked_over_the_main_window() {
    let prompter = MockSecretPrompter::with_secrets(&["1234"]);

    secret_for_the_batch_over(
        &ATokenThatAcceptsOnly1234,
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str(""),
        OriginWindow::Main,
    )
    .expect("el PIN es el bueno");

    assert_eq!(
        prompter.recorded_requests()[0].origin_window,
        Some(OriginWindow::Main)
    );
}

#[test]
fn a_wrong_pin_for_a_batch_is_asked_again_before_the_batch_runs() {
    let prompter = MockSecretPrompter::with_secrets(&["0000", "1234"]);

    let secret = secret_for_the_batch(
        &ATokenThatAcceptsOnly1234,
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str(""),
    )
    .expect("el segundo PIN es el bueno");

    assert_eq!(secret.expose_secret(), Ok("1234"));
    let asked = prompter.recorded_requests();
    assert_eq!(asked.len(), 2, "el PIN equivocado se vuelve a pedir");
    assert!(!asked[0].incorrect_secret);
    assert!(asked[1].incorrect_secret, "la segunda vez avisa del error");
}

#[test]
fn a_batch_whose_pin_dialog_is_cancelled_is_not_asked_again() {
    let failure = secret_for_the_batch(
        &ATokenThatAcceptsOnly1234,
        &a_certificate("FIRMA", b"der"),
        &PreconfiguredSecretPrompter::cancelling(),
        Language::Spanish,
        &ProtectedSecret::from_str(""),
    )
    .expect_err("cancelar el diálogo no deja secreto");

    assert_eq!(failure.situation, "userCancelled");
}

#[test]
fn a_batch_whose_certificate_needs_no_pin_is_signed_without_asking() {
    use crate::identity::application::tests::NoToken;

    let prompter = MockSecretPrompter::with_secrets(&[]);

    let secret = secret_for_the_batch(
        &NoToken,
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str(""),
    )
    .expect("sin PIN no hay nada que pedir");

    assert!(secret.is_empty());
    assert!(
        prompter.recorded_requests().is_empty(),
        "no sale el diálogo"
    );
}

#[test]
fn a_pin_typed_in_the_window_closes_the_batch_without_the_dialog() {
    let prompter = MockSecretPrompter::with_secrets(&[]);

    let secret = secret_for_the_batch(
        &ATokenThatAcceptsOnly1234,
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str("1234"),
    )
    .expect("el PIN tecleado se usa tal cual");

    assert_eq!(secret.expose_secret(), Ok("1234"));
    assert!(
        prompter.recorded_requests().is_empty(),
        "no sale el diálogo"
    );
}

#[test]
fn the_open_cycle_is_signed_with_the_typed_pin_or_through_the_dialog() {
    use crate::identity::application::tests::NoToken;

    let session = SigningSession::default();
    let prompter = MockSecretPrompter::with_secrets(&[]);

    for pin in ["1234", ""] {
        let failure = signed_on_the_token(
            &NoToken,
            &session,
            &prompter,
            Language::Spanish,
            &ProtectedSecret::from_str(pin),
            OriginWindow::Main,
        )
        .expect_err("sin ciclo abierto no hay nada que firmar");
        assert_eq!(failure.situation, "unknown", "con PIN «{pin}»");
    }
}

/// Un token que pide el PIN en pantalla y solo firma cuando llega `correct_pin`.
struct ATokenThatSignsOnceThePinIsRight {
    attempts: RefCell<usize>,
}

impl Signer for ATokenThatSignsOnceThePinIsRight {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::TypedOnScreen)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        *self.attempts.borrow_mut() += 1;
        if secret.as_str() == Ok("correct_pin") {
            Ok(data.to_vec())
        } else {
            Err(TokenError::new(Situation::IncorrectPin, "PIN incorrecto"))
        }
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        Ok(())
    }
}

#[test]
fn the_token_secret_is_asked_over_the_main_window() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatSignsOnceThePinIsRight {
        attempts: RefCell::new(0),
    };
    let session = a_session_with_open_cycle(&signer, &certificate);
    let mock = MockSecretPrompter::with_secrets(&["correct_pin"]);

    sign_on_token_with_prompter(
        &signer,
        &session,
        &mock,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("deberia firmar");

    assert_eq!(
        mock.recorded_requests()[0].origin_window,
        Some(OriginWindow::Main)
    );
}

#[test]
fn sign_on_token_with_prompter_retries_after_an_incorrect_pin() {
    use crate::identity::domain::secret::SecretName;

    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatSignsOnceThePinIsRight {
        attempts: RefCell::new(0),
    };
    let session = a_session_with_open_cycle(&signer, &certificate);
    let mock = MockSecretPrompter::with_secrets(&["wrong_pin", "correct_pin"]);

    sign_on_token_with_prompter(
        &signer,
        &session,
        &mock,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("deberia firmar tras corregir el PIN");

    assert_eq!(*signer.attempts.borrow(), 2);
    let recorded = mock.recorded_requests();
    assert_eq!(recorded.len(), 2);
    assert!(!recorded[0].incorrect_secret);
    assert!(
        recorded[1].incorrect_secret,
        "la segunda vez avisa del error"
    );
    assert_eq!(recorded[0].secret, SecretName::Pin);
}

#[test]
fn sign_on_token_with_prompter_cancellation_aborts_the_cycle() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatSignsOnceThePinIsRight {
        attempts: RefCell::new(0),
    };
    let session = a_session_with_open_cycle(&signer, &certificate);

    let failure = sign_on_token_with_prompter(
        &signer,
        &session,
        &PreconfiguredSecretPrompter::cancelling(),
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect_err("cancelar el dialogo no deja firmar");

    assert_eq!(failure.situation, "userCancelled");
}

#[test]
fn sign_on_token_with_prompter_names_the_secret_for_a_file_store() {
    use crate::identity::domain::secret::SecretName;
    use crate::identity::domain::store::Store;

    let certificate = TokenCertificate::new(
        CertificateRef::new(
            Store::nss(
                "/usr/lib/libsoftokn3.so",
                std::path::Path::new("/home/quien/.mozilla/firefox/perfil"),
            ),
            "NSS Certificate DB",
            "FIRMA",
            vec![0x01],
        ),
        a_usable_certificate("FIRMA").der().to_vec(),
    );
    let signer = ATokenThatSignsOnceThePinIsRight {
        attempts: RefCell::new(0),
    };
    let session = a_session_with_open_cycle(&signer, &certificate);
    let mock = MockSecretPrompter::with_secrets(&["correct_pin"]);

    sign_on_token_with_prompter(
        &signer,
        &session,
        &mock,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("deberia firmar");

    assert_eq!(mock.recorded_requests()[0].secret, SecretName::Password);
}

/// Un token cuyo almacén no exige secreto: firma sin abrir el diálogo (ADR-0001).
struct ATokenThatSignsWithoutAsking;

impl Signer for ATokenThatSignsWithoutAsking {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::NotNeeded)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        assert!(secret.is_empty(), "firma con el secreto vacio, sin pedirlo");
        Ok(data.to_vec())
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        unreachable!("un almacen sin secreto no abre el dialogo que lo aceptaria")
    }
}

#[test]
fn a_store_that_needs_no_secret_signs_without_opening_the_dialog() {
    let certificate = a_usable_certificate("FIRMA");
    let session = a_session_with_open_cycle(&ATokenThatSignsWithoutAsking, &certificate);
    let prompter = MockSecretPrompter::with_secrets(&[]);

    sign_on_token_with_prompter(
        &ATokenThatSignsWithoutAsking,
        &session,
        &prompter,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("firma sin pedir el secreto");

    assert!(
        prompter.recorded_requests().is_empty(),
        "no abre el dialogo"
    );
}

/// Un token que pide el PIN en pantalla, solo firma con `correct_pin` y tras un fallo dice estar en su último intento.
struct ATokenOnItsFinalTryAfterAFailure {
    failures: RefCell<usize>,
}

impl Signer for ATokenOnItsFinalTryAfterAFailure {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::TypedOnScreen)
    }

    fn pin_warning(&self, _reference: &CertificateRef) -> Result<PinWarning, TokenError> {
        Ok(if *self.failures.borrow() == 0 {
            PinWarning::Quiet
        } else {
            PinWarning::FinalTry
        })
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        if secret.as_str() == Ok("correct_pin") {
            return Ok(data.to_vec());
        }
        *self.failures.borrow_mut() += 1;
        Err(TokenError::new(Situation::IncorrectPin, "PIN incorrecto"))
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        Ok(())
    }
}

#[test]
fn the_main_window_dialog_after_a_failure_carries_the_warning_read_again() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenOnItsFinalTryAfterAFailure {
        failures: RefCell::new(0),
    };
    let session = a_session_with_open_cycle(&signer, &certificate);
    let mock = MockSecretPrompter::with_secrets(&["wrong_pin", "correct_pin"]);

    sign_on_token_with_prompter(
        &signer,
        &session,
        &mock,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("deberia firmar tras corregir el PIN");

    let warnings: Vec<PinWarning> = mock
        .recorded_requests()
        .iter()
        .map(|request| request.pin_warning)
        .collect();
    assert_eq!(warnings, vec![PinWarning::Quiet, PinWarning::FinalTry]);
}

/// Un token que da sus intentos restantes exactos, solo acepta `1234` y gasta uno con cada PIN incorrecto.
struct ATokenThatCountsItsAttempts {
    left: RefCell<u32>,
}

impl ATokenThatCountsItsAttempts {
    fn with(left: u32) -> Self {
        Self {
            left: RefCell::new(left),
        }
    }

    fn tried(&self, secret: &ProtectedSecret) -> Result<(), TokenError> {
        if secret.as_bytes() == b"1234" {
            return Ok(());
        }
        *self.left.borrow_mut() -= 1;
        Err(TokenError::new(Situation::IncorrectPin, "PIN incorrecto")
            .with_attempts_left(*self.left.borrow()))
    }
}

impl Signer for ATokenThatCountsItsAttempts {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::TypedOnScreen)
    }

    fn pin_warning(&self, _reference: &CertificateRef) -> Result<PinWarning, TokenError> {
        Ok(PinWarning::AttemptsLeft(*self.left.borrow()))
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        self.tried(secret).map(|()| data.to_vec())
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        self.tried(secret)
    }
}

#[test]
fn a_card_with_no_attempts_left_ends_the_signature_as_a_locked_pin_without_a_dialog() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatCountsItsAttempts::with(0);
    let session = a_session_with_open_cycle(&signer, &certificate);
    let prompter = MockSecretPrompter::with_secrets(&[]);

    let failure = sign_on_token_with_prompter(
        &signer,
        &session,
        &prompter,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect_err("sin intentos no se firma");

    assert_eq!(failure.situation, "pinLocked");
    assert_eq!(failure.attempts_left, Some(0));
    assert!(prompter.recorded_requests().is_empty(), "no hay diálogo");
}

#[test]
fn a_batch_on_a_card_with_no_attempts_left_ends_as_a_locked_pin_without_a_dialog() {
    let prompter = MockSecretPrompter::with_secrets(&[]);

    let failure = secret_for_the_batch(
        &ATokenThatCountsItsAttempts::with(0),
        &a_certificate("FIRMA", b"der"),
        &prompter,
        Language::Spanish,
        &ProtectedSecret::from_str(""),
    )
    .expect_err("sin intentos no hay secreto del lote");

    assert_eq!(failure.situation, "pinLocked");
    assert!(prompter.recorded_requests().is_empty(), "no hay diálogo");
}

#[test]
fn each_dialog_carries_the_exact_attempts_left_read_again_after_a_wrong_pin() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatCountsItsAttempts::with(3);
    let session = a_session_with_open_cycle(&signer, &certificate);
    let prompter = MockSecretPrompter::with_secrets(&["0000", "1234"]);

    sign_on_token_with_prompter(
        &signer,
        &session,
        &prompter,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect("firma tras corregir el PIN");

    let warnings: Vec<PinWarning> = prompter
        .recorded_requests()
        .iter()
        .map(|request| request.pin_warning)
        .collect();
    assert_eq!(
        warnings,
        vec![PinWarning::AttemptsLeft(3), PinWarning::AttemptsLeft(2)]
    );
}

#[test]
fn spending_the_last_attempt_ends_as_a_locked_pin_without_asking_again() {
    let certificate = a_usable_certificate("FIRMA");
    let signer = ATokenThatCountsItsAttempts::with(1);
    let session = a_session_with_open_cycle(&signer, &certificate);
    let prompter = MockSecretPrompter::with_secrets(&["0000"]);

    let failure = sign_on_token_with_prompter(
        &signer,
        &session,
        &prompter,
        Language::Spanish,
        OriginWindow::Main,
    )
    .expect_err("el último intento fallido bloquea");

    assert_eq!(failure.situation, "pinLocked");
    assert_eq!(
        prompter.recorded_requests().len(),
        1,
        "no se vuelve a pedir"
    );
}
