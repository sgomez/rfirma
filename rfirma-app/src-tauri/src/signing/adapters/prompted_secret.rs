//! Compone el ciclo de firma con el diálogo interactivo del secreto, cuyo puerto es de `identity` (ADR-0001, ADR-0014).

use crate::crossing::Failure;
use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::error::{Situation, TokenError};
use crate::identity::domain::holder::prompted_holder_of;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::{PinWarning, SecretName, StoreSecret};
use crate::identity::ports::{
    prompted_until_accepted, OriginWindow, PromptedError, SecretPromptRequest, SecretPrompter,
};
use crate::signing::application::cycle::CycleError;
use crate::signing::application::session::{self, CycleFailure, SigningSession};
use crate::signing::domain::Language;
use crate::signing::ports::{in_one_login, Signer};

fn secret_was_rejected(failure: &CycleFailure) -> bool {
    matches!(
        failure,
        CycleFailure::Cycle(CycleError::Token(error)) if error.situation() == Situation::IncorrectPin
    )
}

fn cycle_prompt_failure(error: PromptedError<CycleFailure>) -> Failure {
    match error {
        PromptedError::Prompt(prompt) => Failure::from(prompt),
        PromptedError::Attempt(failure) => Failure::from(failure),
    }
}

/// Fase de firma en el token, pidiendo el secreto por diálogo solo si el almacén lo requiere (ADR-0001, ADR-0014).
pub fn sign_on_token_with_prompter(
    signer: &dyn Signer,
    session: &SigningSession,
    prompter: &dyn SecretPrompter,
    language: Language,
    origin_window: OriginWindow,
) -> Result<(), Failure> {
    let certificate = session::certificate_of(session)?;
    if signer.secret_of(&certificate)? != StoreSecret::TypedOnScreen {
        return Ok(session::sign_on_token(
            signer,
            session,
            &ProtectedSecret::new(b""),
        )?);
    }
    let (secret, holder) = session::secret_prompt_context(session)?;
    let request = SecretPromptRequest {
        secret,
        holder,
        language,
        incorrect_secret: false,
        pin_warning: PinWarning::Quiet,
        origin_window: Some(origin_window),
    };
    prompted_until_accepted(
        prompter,
        request,
        || Ok(signer.pin_warning(&certificate)?),
        |typed| session::sign_on_token(signer, session, typed),
        secret_was_rejected,
    )
    .map(|_| ())
    .map_err(cycle_prompt_failure)
}

/// Firma el ciclo abierto con el secreto tecleado, o pidiéndolo al diálogo si llega vacío.
pub fn signed_on_the_token(
    signer: &dyn Signer,
    session: &SigningSession,
    prompter: &dyn SecretPrompter,
    language: Language,
    secret: &ProtectedSecret,
    origin_window: OriginWindow,
) -> Result<(), Failure> {
    if secret.is_empty() {
        return sign_on_token_with_prompter(signer, session, prompter, language, origin_window);
    }
    Ok(session::sign_on_token(signer, session, secret)?)
}

fn token_secret_rejected(error: &TokenError) -> bool {
    error.situation() == Situation::IncorrectPin
}

/// El secreto del lote de la sede: el tecleado, el que el token acepta tras el diálogo, o vacío si no lo pide.
pub fn secret_for_the_batch(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
    prompter: &dyn SecretPrompter,
    language: Language,
    typed: &ProtectedSecret,
) -> Result<ProtectedSecret, Failure> {
    secret_for_the_batch_over(
        signer,
        certificate,
        prompter,
        language,
        typed,
        OriginWindow::Site,
    )
}

/// El secreto de un lote, pedido sobre la ventana que lo empezó.
pub fn secret_for_the_batch_over(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
    prompter: &dyn SecretPrompter,
    language: Language,
    typed: &ProtectedSecret,
    origin_window: OriginWindow,
) -> Result<ProtectedSecret, Failure> {
    if !typed.is_empty() {
        return Ok(ProtectedSecret::new(typed.as_bytes()));
    }
    let mode = signer.secret_of(certificate.reference())?;
    if mode != StoreSecret::TypedOnScreen {
        return Ok(ProtectedSecret::new(b""));
    }
    let request = SecretPromptRequest {
        secret: SecretName::of(certificate.reference().store().class()),
        holder: prompted_holder_of(certificate.der()),
        language,
        incorrect_secret: false,
        pin_warning: PinWarning::Quiet,
        origin_window: Some(origin_window),
    };
    let (secret, ()) = prompted_until_accepted(
        prompter,
        request,
        || signer.pin_warning(certificate.reference()),
        |secret| signer.accepts_the_secret(certificate.reference(), secret),
        token_secret_rejected,
    )
    .map_err(|error| match error {
        PromptedError::Prompt(prompt) => Failure::from(prompt),
        PromptedError::Attempt(token_error) => Failure::from(token_error),
    })?;
    Ok(secret)
}

/// El lote entero con el secreto del lote: lo pide una vez, o toma el tecleado, y firma con él cada elemento (ADR-0047).
pub fn batch_signed_with_one_secret(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
    prompter: &dyn SecretPrompter,
    language: Language,
    typed: &ProtectedSecret,
    sign_the_batch: impl FnOnce(&ProtectedSecret) -> Result<(), Failure>,
) -> Result<(), Failure> {
    in_one_login(signer, certificate.reference(), || {
        let secret = secret_for_the_batch(signer, certificate, prompter, language, typed)?;
        sign_the_batch(&secret)
    })
}

#[cfg(test)]
mod tests;
