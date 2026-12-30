use super::*;

#[test]
fn there_is_no_keyring_for_any_secret_yet() {
    let entry = KeyringEntry::named("prueba");
    let secret = ProtectedSecret::from_str("secreto");

    assert_eq!(
        PendingMacosKeychain::new().err(),
        Some(KeyringError::NoKeyring)
    );
    assert_eq!(
        PendingMacosKeychain.read(&entry),
        Err(KeyringError::NoKeyring)
    );
    assert_eq!(
        PendingMacosKeychain.save(&entry, &secret),
        Err(KeyringError::NoKeyring)
    );
    assert_eq!(
        PendingMacosKeychain.forget(&entry),
        Err(KeyringError::NoKeyring)
    );
}
