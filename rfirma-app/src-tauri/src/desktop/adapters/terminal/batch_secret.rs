//! La firma de un documento de `masssign` con el PIN del lote: se pide una vez, se reutiliza y se olvida si es incorrecto o se corta con Ctrl-C.

use super::*;

impl RootsSigner<'_> {
    pub(super) fn signed_on_the_token_in_a_batch(
        &self,
        signer: &dyn Signer,
        request: &CommandLineSigning<'_>,
        secret: &mut Option<ProtectedSecret>,
    ) -> Result<(), BatchSigningFailure> {
        let kind = self.begun(request, signer).map_err(of_the_document)?;
        if kind == StoreSecret::TypedOnScreen {
            return self.signed_with_the_batch_secret(signer, request, secret);
        }
        self.signed_with(signer, &ProtectedSecret::new(b""))
            .map_err(of_the_document)
    }

    fn signed_with_the_batch_secret(
        &self,
        signer: &dyn Signer,
        request: &CommandLineSigning<'_>,
        secret: &mut Option<ProtectedSecret>,
    ) -> Result<(), BatchSigningFailure> {
        if let Some(typed) = secret.as_ref() {
            return self.signed_with(signer, typed).map_err(of_the_document);
        }
        let typed = self.first_batch_secret(signer, request)?;
        let signed = self.signed_with(signer, &typed);
        kept_unless_the_pin_is_wrong(signed, typed, secret)
    }

    fn first_batch_secret(
        &self,
        signer: &dyn Signer,
        request: &CommandLineSigning<'_>,
    ) -> Result<ProtectedSecret, BatchSigningFailure> {
        let typed = self
            .secret_asked_once(signer, request)
            .map_err(BatchSigningFailure::Unopened)?;
        if request.terminal.interrupted() {
            return Err(BatchSigningFailure::Unopened(
                "se ha cortado con Ctrl-C la petición del PIN".to_owned(),
            ));
        }
        Ok(typed)
    }

    fn signed_with(&self, signer: &dyn Signer, typed: &ProtectedSecret) -> Result<(), Failure> {
        self.signing
            .sign_on_token(signer, typed)
            .map_err(Failure::from)
    }

    fn secret_asked_once(
        &self,
        signer: &dyn Signer,
        request: &CommandLineSigning<'_>,
    ) -> Result<ProtectedSecret, String> {
        if let Some(typed) = request.typed_in_the_window {
            return Ok(ProtectedSecret::new(typed.as_bytes()));
        }
        if let Some(descriptor) = request.password_fd {
            return request.descriptor.read(descriptor);
        }
        let reference = request.certificate.reference();
        let warning = signer
            .pin_warning(reference)
            .and_then(PinWarning::unless_locked)
            .map_err(|error| Failure::from(error).detail)?;
        if request.terminal.is_interactive() {
            return request.terminal.secret(&AskedSecret {
                name: SecretName::of(reference.store().class()),
                alias: reference.label(),
                incorrect: false,
                warning,
            });
        }
        self.identity
            .prompter
            .prompt_secret(&SecretPromptRequest {
                secret: SecretName::of(reference.store().class()),
                holder: prompted_holder_of(request.certificate.der()),
                language: Language::Spanish,
                incorrect_secret: false,
                pin_warning: warning,
                origin_window: None,
            })
            .map_err(|prompt| {
                format!(
                    "no hay terminal ni --password-fd con el que pedir el PIN, y el diálogo de escritorio falla ({prompt})"
                )
            })
    }
}

fn kept_unless_the_pin_is_wrong(
    signed: Result<(), Failure>,
    typed: ProtectedSecret,
    secret: &mut Option<ProtectedSecret>,
) -> Result<(), BatchSigningFailure> {
    match signed {
        Err(failure) if failure.situation == situation_name(Situation::IncorrectPin) => {
            Err(BatchSigningFailure::Unopened(failure.detail))
        }
        signed => {
            *secret = Some(typed);
            signed.map_err(of_the_document)
        }
    }
}

pub(super) fn of_the_document(failure: Failure) -> BatchSigningFailure {
    BatchSigningFailure::Document {
        situation: failure.situation,
        detail: failure.detail,
    }
}
