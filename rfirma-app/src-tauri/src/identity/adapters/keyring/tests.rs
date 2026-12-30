use std::sync::Arc;

use tempfile::tempdir;

use super::*;
use crate::identity::ports::Keyring as _;

/// El llavero de fichero del propio crate `oo7`, en un directorio temporal, sin D-Bus.
fn a_file_backed_keyring() -> (tempfile::TempDir, RealKeyring) {
    let directory = tempdir().expect("crea un directorio temporal");
    let path = directory.path().join("almacen.keyring");
    let secret = oo7::Secret::text("clave de prueba del llavero de fichero");

    let backend =
        block_on(oo7::file::Keyring::load(&path, secret)).expect("abre el llavero de fichero");

    (
        directory,
        RealKeyring::from_backend(oo7::Keyring::File(Arc::new(backend))),
    )
}

#[test]
fn a_keyring_without_an_item_yet_has_no_pin() {
    let (_directory, keyring) = a_file_backed_keyring();

    assert_eq!(keyring.pin(), Err(KeyringError::PinMissing));
}

#[test]
fn create_pin_can_be_read_back() {
    let (_directory, keyring) = a_file_backed_keyring();

    let created = keyring.create_pin().expect("crea el PIN");
    let read = keyring.pin().expect("lee el PIN creado");

    assert_eq!(created, read);
}

#[test]
fn get_or_create_pin_creates_only_once() {
    let (_directory, keyring) = a_file_backed_keyring();

    let first = keyring.get_or_create_pin().expect("crea el PIN");
    let second = keyring
        .get_or_create_pin()
        .expect("reutiliza el PIN creado");

    assert_eq!(first, second);
}

#[tokio::test(flavor = "multi_thread")]
async fn get_or_create_pin_from_within_an_async_tokio_context_does_not_panic() {
    let (_directory, keyring) = a_file_backed_keyring();

    let pin = keyring.get_or_create_pin().expect("crea el PIN");
    let read = keyring.pin().expect("lee el PIN creado");

    assert_eq!(pin, read);
}

fn secret(text: &str) -> ProtectedSecret {
    ProtectedSecret::from_str(text)
}

#[test]
fn a_name_never_saved_has_no_secret_even_with_others_saved() {
    let (_directory, keyring) = a_file_backed_keyring();
    keyring
        .save(&KeyringEntry::named("sesion"), &secret("uno"))
        .expect("guarda");

    assert_eq!(keyring.read(&KeyringEntry::named("otra")), Ok(None));
}

#[test]
fn several_named_secrets_and_the_pin_live_side_by_side() {
    let (_directory, keyring) = a_file_backed_keyring();
    let pin = keyring.create_pin().expect("crea el PIN");
    let (first, second) = (
        KeyringEntry::named("ronda-a"),
        KeyringEntry::named("ronda-A"),
    );

    keyring.save(&first, &secret("uno")).expect("guarda");
    keyring.save(&second, &secret("dos")).expect("guarda");

    assert_eq!(keyring.read(&first), Ok(Some(secret("uno"))));
    assert_eq!(keyring.read(&second), Ok(Some(secret("dos"))));
    assert_eq!(keyring.pin(), Ok(pin));
}

#[test]
fn saving_again_replaces_the_secret() {
    let (_directory, keyring) = a_file_backed_keyring();
    let entry = KeyringEntry::named("sesion");
    keyring.save(&entry, &secret("viejo")).expect("guarda");

    keyring.save(&entry, &secret("nuevo")).expect("sustituye");

    assert_eq!(keyring.read(&entry), Ok(Some(secret("nuevo"))));
    keyring.forget(&entry).expect("borra");
    assert_eq!(keyring.read(&entry), Ok(None), "no queda el viejo debajo");
}

#[test]
fn forgetting_a_secret_leaves_the_others_and_can_be_repeated() {
    let (_directory, keyring) = a_file_backed_keyring();
    let (gone, kept) = (KeyringEntry::named("una"), KeyringEntry::named("otra"));
    keyring.save(&gone, &secret("uno")).expect("guarda");
    keyring.save(&kept, &secret("dos")).expect("guarda");

    keyring.forget(&gone).expect("borra");
    keyring
        .forget(&gone)
        .expect("borrar lo que no está no falla");

    assert_eq!(keyring.read(&gone), Ok(None));
    assert_eq!(keyring.read(&kept), Ok(Some(secret("dos"))));
}

const ATTRIBUTES_OF_THE_PIN_ALREADY_SAVED: [(&str, &str); 1] = [("purpose", "rfirma-almacen-pin")];

#[test]
fn the_pin_saved_by_an_earlier_version_is_still_read() {
    let (_directory, keyring) = a_file_backed_keyring();
    let attributes = HashMap::from(ATTRIBUTES_OF_THE_PIN_ALREADY_SAVED);
    block_on(
        keyring
            .backend
            .create_item("Almacén de rFirma", &attributes, "ya guardado", true),
    )
    .expect("guarda como la versión anterior");

    assert_eq!(keyring.get_or_create_pin(), Ok(secret("ya guardado")));
}

#[test]
fn each_item_is_labelled_for_whoever_looks_at_the_keyring() {
    let (_directory, keyring) = a_file_backed_keyring();
    keyring.create_pin().expect("crea el PIN");
    keyring
        .save(&KeyringEntry::named("sesion"), &secret("uno"))
        .expect("guarda");

    let mut labels: Vec<_> = block_on(keyring.backend.as_file().items())
        .expect("lista")
        .into_iter()
        .map(|item| item.expect("se descifra").label().to_owned())
        .collect();
    labels.sort();

    assert_eq!(labels, ["Almacén de rFirma", "rFirma: sesion"]);
}

fn portal_answer(response: oo7::ashpd::desktop::ResponseError) -> oo7::Error {
    oo7::Error::File(oo7::file::Error::Portal(oo7::ashpd::Error::Response(
        response,
    )))
}

#[test]
fn a_cancelled_portal_answer_is_access_not_given() {
    let error = portal_answer(oo7::ashpd::desktop::ResponseError::Cancelled);

    assert_eq!(classify(error), KeyringError::AccessDenied);
}

#[test]
fn a_failed_portal_answer_is_a_key_not_delivered() {
    let error = portal_answer(oo7::ashpd::desktop::ResponseError::Other);

    assert_eq!(classify(error), KeyringError::KeyNotDelivered);
}

#[test]
fn a_dismissed_secret_service_prompt_is_access_not_given() {
    let error = oo7::Error::DBus(oo7::dbus::Error::Dismissed);

    assert_eq!(classify(error), KeyringError::AccessDenied);
}

#[test]
fn a_missing_portal_or_a_dbus_failure_is_no_keyring() {
    let missing = oo7::Error::File(oo7::file::Error::Portal(oo7::ashpd::Error::PortalNotFound(
        "org.freedesktop.portal.Secret".try_into().unwrap(),
    )));
    let dbus = oo7::Error::DBus(oo7::dbus::Error::NotFound("login".into()));

    assert_eq!(classify(missing), KeyringError::NoKeyring);
    assert_eq!(classify(dbus), KeyringError::NoKeyring);
}
