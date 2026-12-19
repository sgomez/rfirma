use std::sync::Arc;

use tempfile::tempdir;

use super::*;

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
