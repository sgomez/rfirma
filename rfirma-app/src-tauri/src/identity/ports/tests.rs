use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

use super::{
    prompted_until_accepted, Keyring, NamedSecrets, PromptedError, SecretName, SecretPromptError,
    SecretPromptRequest, SecretPrompter,
};
use crate::identity::domain::error::{Situation, TokenError};
use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::PinWarning;
use crate::signing::domain::Language;

/// Un prompter que devuelve, en orden, los secretos o fallos programados.
struct AScriptedPrompter {
    responses: Mutex<Vec<Result<ProtectedSecret, SecretPromptError>>>,
    recorded: Mutex<Vec<SecretPromptRequest>>,
}

impl AScriptedPrompter {
    fn with(responses: Vec<Result<ProtectedSecret, SecretPromptError>>) -> Self {
        Self {
            responses: Mutex::new(responses),
            recorded: Mutex::new(Vec::new()),
        }
    }
}

impl SecretPrompter for AScriptedPrompter {
    fn prompt_secret(
        &self,
        request: &SecretPromptRequest,
    ) -> Result<ProtectedSecret, SecretPromptError> {
        self.recorded.lock().unwrap().push(request.clone());
        self.responses.lock().unwrap().remove(0)
    }
}

fn a_request() -> SecretPromptRequest {
    SecretPromptRequest {
        secret: SecretName::Pin,
        holder: None,
        language: Language::Spanish,
        incorrect_secret: false,
        pin_warning: PinWarning::Quiet,
        origin_window: None,
    }
}

fn rejected() -> TokenError {
    TokenError::new(Situation::IncorrectPin, "rechazado")
}

fn unrelated() -> TokenError {
    TokenError::new(Situation::TokenAbsent, "otro fallo")
}

fn is_rejected(error: &TokenError) -> bool {
    error.situation() == Situation::IncorrectPin
}

#[test]
fn accepts_the_secret_on_the_first_try() {
    let prompter = AScriptedPrompter::with(vec![Ok(ProtectedSecret::from_str("1234"))]);

    let (secret, done) = prompted_until_accepted(
        &prompter,
        a_request(),
        || Ok(PinWarning::Quiet),
        |secret| -> Result<(), TokenError> {
            assert_eq!(secret.expose_secret(), Ok("1234"));
            Ok(())
        },
        |_| false,
    )
    .expect("el primer intento ya vale");

    assert_eq!(secret.expose_secret(), Ok("1234"));
    assert_eq!(done, ());
    assert_eq!(prompter.recorded.lock().unwrap().len(), 1);
}

#[test]
fn retries_only_when_the_attempt_says_the_secret_was_rejected() {
    let prompter = AScriptedPrompter::with(vec![
        Ok(ProtectedSecret::from_str("wrong")),
        Ok(ProtectedSecret::from_str("right")),
    ]);

    let (secret, ()) = prompted_until_accepted(
        &prompter,
        a_request(),
        || Ok(PinWarning::Quiet),
        |secret| {
            if secret.expose_secret() == Ok("right") {
                Ok(())
            } else {
                Err(rejected())
            }
        },
        is_rejected,
    )
    .expect("el segundo intento acierta");

    assert_eq!(secret.expose_secret(), Ok("right"));
    let recorded = prompter.recorded.lock().unwrap();
    assert_eq!(recorded.len(), 2, "se pidio dos veces");
    assert!(!recorded[0].incorrect_secret);
    assert!(
        recorded[1].incorrect_secret,
        "la segunda vez avisa del error"
    );
}

#[test]
fn stops_without_retrying_when_the_attempt_is_not_a_rejection() {
    let prompter = AScriptedPrompter::with(vec![Ok(ProtectedSecret::from_str("1234"))]);

    let error = prompted_until_accepted(
        &prompter,
        a_request(),
        || Ok(PinWarning::Quiet),
        |_| -> Result<(), TokenError> { Err(unrelated()) },
        is_rejected,
    )
    .expect_err("un rechazo que no es de secreto no se reintenta");

    assert!(matches!(error, PromptedError::Attempt(failure) if failure == unrelated()));
    assert_eq!(
        prompter.recorded.lock().unwrap().len(),
        1,
        "no hay segundo intento"
    );
}

#[test]
fn a_cancelled_prompt_stops_the_loop_without_attempting() {
    let prompter = AScriptedPrompter::with(vec![Err(SecretPromptError::Cancelled)]);

    let error = prompted_until_accepted(
        &prompter,
        a_request(),
        || Ok(PinWarning::Quiet),
        |_| -> Result<(), TokenError> { unreachable!("cancelar no llega a intentarlo") },
        |_| true,
    )
    .expect_err("cancelar el dialogo aborta");

    assert!(matches!(
        error,
        PromptedError::Prompt(SecretPromptError::Cancelled)
    ));
}

#[test]
fn a_card_with_no_attempts_left_ends_as_a_locked_pin_without_a_dialog() {
    let prompter = AScriptedPrompter::with(vec![]);

    let error = prompted_until_accepted(
        &prompter,
        a_request(),
        || Ok(PinWarning::AttemptsLeft(0)),
        |_| -> Result<(), TokenError> { unreachable!("sin intentos no se envía el PIN") },
        is_rejected,
    )
    .expect_err("sin intentos, el PIN está bloqueado");

    assert!(matches!(
        error,
        PromptedError::Attempt(failure) if failure.situation() == Situation::PinLocked
    ));
    assert!(
        prompter.recorded.lock().unwrap().is_empty(),
        "no hay diálogo"
    );
}

/// Un llavero en memoria: `None` es un equipo sin llavero.
struct AMemoryKeyring {
    secrets: Option<RefCell<HashMap<KeyringEntry, String>>>,
}

impl AMemoryKeyring {
    fn without_a_keyring() -> Self {
        Self { secrets: None }
    }

    fn without_a_pin() -> Self {
        Self {
            secrets: Some(RefCell::default()),
        }
    }

    fn with_pin(pin: &str) -> Self {
        let keyring = Self::without_a_pin();
        keyring
            .save(&KeyringEntry::store_pin(), &ProtectedSecret::from_str(pin))
            .expect("hay llavero");
        keyring
    }

    fn secrets(&self) -> Result<&RefCell<HashMap<KeyringEntry, String>>, KeyringError> {
        self.secrets.as_ref().ok_or(KeyringError::NoKeyring)
    }
}

impl NamedSecrets for AMemoryKeyring {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        let secrets = self.secrets()?.borrow();
        Ok(secrets
            .get(entry)
            .map(|text| ProtectedSecret::from_str(text)))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let text = secret.as_str().expect("es UTF-8").to_owned();
        self.secrets()?.borrow_mut().insert(entry.clone(), text);
        Ok(())
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        self.secrets()?.borrow_mut().remove(entry);
        Ok(())
    }
}

#[test]
fn get_or_create_pin_creates_the_pin_the_first_time() {
    let keyring = AMemoryKeyring::without_a_pin();

    let created = keyring.get_or_create_pin().expect("crea el PIN");

    assert_eq!(keyring.pin().expect("ya esta guardado"), created);
}

#[test]
fn get_or_create_pin_reuses_the_existing_pin() {
    let keyring = AMemoryKeyring::with_pin("ya-existente");

    let pin = keyring.get_or_create_pin().expect("lee el PIN existente");

    assert_eq!(pin, ProtectedSecret::from_str("ya-existente"));
}

#[test]
fn without_a_keyring_get_or_create_pin_fails_without_creating_anything() {
    let keyring = AMemoryKeyring::without_a_keyring();

    assert_eq!(keyring.get_or_create_pin(), Err(KeyringError::NoKeyring));
}

#[test]
fn a_keyring_with_a_lost_pin_is_told_apart_from_no_keyring_at_all() {
    let lost_pin = AMemoryKeyring::without_a_pin();
    let no_keyring = AMemoryKeyring::without_a_keyring();

    assert_eq!(lost_pin.pin(), Err(KeyringError::PinMissing));
    assert_eq!(no_keyring.pin(), Err(KeyringError::NoKeyring));
}
