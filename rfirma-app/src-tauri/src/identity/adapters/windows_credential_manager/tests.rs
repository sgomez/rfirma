use super::*;
use crate::identity::ports::Keyring as _;

/// Un prefijo propio de la prueba, que borra al acabar las credenciales de `names` y el PIN.
struct ScratchCredentials {
    manager: WindowsCredentialManager,
    names: &'static [&'static str],
}

impl ScratchCredentials {
    fn new(tag: &str, names: &'static [&'static str]) -> Self {
        Self {
            manager: WindowsCredentialManager::under(&format!(
                "rfirma-test/{tag}-{}/",
                std::process::id()
            )),
            names,
        }
    }
}

impl Drop for ScratchCredentials {
    fn drop(&mut self) {
        let _ = self.manager.forget(&KeyringEntry::store_pin());
        for name in self.names {
            let _ = self.manager.forget(&KeyringEntry::named(*name));
        }
    }
}

fn secret(text: &str) -> ProtectedSecret {
    ProtectedSecret::from_str(text)
}

#[test]
fn a_credential_manager_without_the_item_yet_has_no_pin() {
    let scratch = ScratchCredentials::new("empty", &[]);

    assert_eq!(scratch.manager.pin(), Err(KeyringError::PinMissing));
}

#[test]
fn a_credential_without_a_secret_has_no_pin() {
    let scratch = ScratchCredentials::new("blank", &[]);
    let target = scratch.manager.target_of(&KeyringEntry::store_pin());
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..CREDENTIALW::default()
    };
    assert_ne!(unsafe { CredWriteW(&credential, 0) }, 0, "se guarda");

    assert_eq!(scratch.manager.pin(), Err(KeyringError::PinMissing));
}

#[test]
fn create_pin_can_be_read_back() {
    let scratch = ScratchCredentials::new("round-trip", &[]);

    let created = scratch.manager.create_pin().expect("se guarda");

    assert_eq!(scratch.manager.pin().expect("se lee"), created);
    assert_eq!(created.len(), 64);
}

#[test]
fn get_or_create_pin_creates_once_and_then_reads() {
    let scratch = ScratchCredentials::new("once", &[]);

    let first = scratch.manager.get_or_create_pin().expect("lo crea");
    let second = scratch.manager.get_or_create_pin().expect("lo lee");

    assert_eq!(first, second);
}

#[test]
fn the_pin_stays_in_the_credential_of_earlier_versions() {
    let target = WindowsCredentialManager::new()
        .expect("siempre está")
        .target_of(&KeyringEntry::store_pin());

    assert_eq!(
        String::from_utf16(&target).expect("es UTF-16"),
        "rfirma/almacen-pin\0"
    );
}

#[test]
fn several_named_secrets_and_the_pin_live_side_by_side() {
    let scratch = ScratchCredentials::new("several", &["ronda-a", "ronda-A", "ronda-^a"]);
    let pin = scratch.manager.create_pin().expect("crea el PIN");

    for name in scratch.names {
        scratch
            .manager
            .save(&KeyringEntry::named(*name), &secret(name))
            .expect("se guarda");
    }

    for name in scratch.names {
        assert_eq!(
            scratch.manager.read(&KeyringEntry::named(*name)),
            Ok(Some(secret(name)))
        );
    }
    assert_eq!(scratch.manager.pin(), Ok(pin));
}

#[test]
fn saving_again_replaces_the_secret() {
    let scratch = ScratchCredentials::new("replace", &["sesion"]);
    let entry = KeyringEntry::named("sesion");
    scratch
        .manager
        .save(&entry, &secret("viejo"))
        .expect("se guarda");

    scratch
        .manager
        .save(&entry, &secret("nuevo"))
        .expect("se sustituye");

    assert_eq!(scratch.manager.read(&entry), Ok(Some(secret("nuevo"))));
}

#[test]
fn forgetting_a_secret_leaves_the_others_and_can_be_repeated() {
    let scratch = ScratchCredentials::new("forget", &["una", "otra"]);
    let (gone, kept) = (KeyringEntry::named("una"), KeyringEntry::named("otra"));
    scratch
        .manager
        .save(&gone, &secret("uno"))
        .expect("se guarda");
    scratch
        .manager
        .save(&kept, &secret("dos"))
        .expect("se guarda");

    scratch.manager.forget(&gone).expect("se borra");
    scratch
        .manager
        .forget(&gone)
        .expect("borrar lo que no está no falla");

    assert_eq!(scratch.manager.read(&gone), Ok(None));
    assert_eq!(scratch.manager.read(&kept), Ok(Some(secret("dos"))));
}
