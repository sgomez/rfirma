use super::*;
use crate::identity::adapters::macos_store::tests::TemporaryKeychain;
use crate::identity::ports::Keyring as _;

/// rFirma sobre un llavero propio de la prueba, que se borra al acabar.
struct ScratchSecrets {
    secrets: MacosKeychain,
    _temporary: TemporaryKeychain,
}

impl ScratchSecrets {
    fn new() -> Self {
        let temporary = TemporaryKeychain::create();
        Self {
            secrets: MacosKeychain::within(temporary.keychain.clone()),
            _temporary: temporary,
        }
    }

    fn holding(kept: &[(&str, &str)]) -> Self {
        let scratch = Self::new();
        for (name, text) in kept {
            scratch
                .secrets
                .save(&KeyringEntry::named(*name), &secret(text))
                .expect("se guarda");
        }
        scratch
    }

    fn read(&self, name: &str) -> Result<Option<ProtectedSecret>, KeyringError> {
        self.secrets.read(&KeyringEntry::named(name))
    }
}

fn secret(text: &str) -> ProtectedSecret {
    ProtectedSecret::from_str(text)
}

#[test]
fn a_keychain_that_answers_without_the_secret_is_not_a_failure() {
    let scratch = ScratchSecrets::new();

    assert_eq!(scratch.read("sesion"), Ok(None));
    assert_eq!(scratch.secrets.pin(), Err(KeyringError::PinMissing));
}

#[test]
fn several_named_secrets_and_the_pin_live_side_by_side() {
    let scratch = ScratchSecrets::holding(&[("ronda-a", "una"), ("ronda-A", "otra")]);
    let pin = scratch.secrets.create_pin().expect("crea el PIN");

    assert_eq!(scratch.read("ronda-a"), Ok(Some(secret("una"))));
    assert_eq!(scratch.read("ronda-A"), Ok(Some(secret("otra"))));
    assert_eq!(scratch.secrets.pin(), Ok(pin));
}

#[test]
fn another_run_of_rfirma_reads_what_this_one_saved() {
    let scratch = ScratchSecrets::holding(&[("sesion", "de ayer")]);

    let reopened = MacosKeychain::within(scratch.secrets.keychain.clone());

    assert_eq!(
        reopened.read(&KeyringEntry::named("sesion")),
        Ok(Some(secret("de ayer")))
    );
}

#[test]
fn saving_again_replaces_the_secret() {
    let scratch = ScratchSecrets::holding(&[("sesion", "viejo y largo"), ("sesion", "nuevo")]);

    assert_eq!(scratch.read("sesion"), Ok(Some(secret("nuevo"))));
}

#[test]
fn an_empty_secret_reads_as_missing() {
    let scratch = ScratchSecrets::holding(&[("sesion", "")]);

    assert_eq!(scratch.read("sesion"), Ok(None));
}

#[test]
fn forgetting_a_secret_leaves_the_others_and_can_be_repeated() {
    let scratch = ScratchSecrets::holding(&[("una", "uno"), ("otra", "dos")]);
    let gone = KeyringEntry::named("una");

    scratch.secrets.forget(&gone).expect("se borra");
    scratch
        .secrets
        .forget(&gone)
        .expect("borrar lo que no está no falla");

    assert_eq!(scratch.read("una"), Ok(None));
    assert_eq!(scratch.read("otra"), Ok(Some(secret("dos"))));
}

/// Los números de `SecBase.h`.
#[test]
fn a_refusal_is_told_from_a_keychain_that_cannot_ask_and_from_none_at_all() {
    let user_canceled = -128;
    let auth_failed = -25293;
    let interaction_not_allowed = -25308;
    let interaction_required = -25315;
    let no_default_keychain = -25307;

    assert_eq!(classify(user_canceled), KeyringError::AccessDenied);
    assert_eq!(classify(auth_failed), KeyringError::AccessDenied);
    assert_eq!(
        classify(interaction_not_allowed),
        KeyringError::KeyNotDelivered
    );
    assert_eq!(
        classify(interaction_required),
        KeyringError::KeyNotDelivered
    );
    assert_eq!(classify(no_default_keychain), KeyringError::NoKeyring);
}
