//! `MacosKeychain`: cada secreto de rFirma en una contraseña genérica del llavero predeterminado de macOS (ADR-0034, ADR-0040).

use std::ffi::c_void;
use std::ptr;

use core_foundation::base::TCFType;
use security_framework::base::Error;
use security_framework::os::macos::keychain::SecKeychain;
use security_framework::os::macos::keychain_item::SecKeychainItem;
use security_framework_sys::base::SecKeychainItemRef;
use security_framework_sys::keychain::SecKeychainFindGenericPassword;
use security_framework_sys::keychain_item::{SecKeychainItemDelete, SecKeychainItemFreeContent};
use zeroize::Zeroize;

use super::keychain_dialogs::DIALOGS;
use super::macos_status::{
    AUTH_FAILED, DUPLICATE_ITEM, INTERACTION_NOT_ALLOWED, INTERACTION_REQUIRED, ITEM_NOT_FOUND,
    USER_CANCELED,
};
use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecrets;

// Se lee en Acceso a Llaveros y en la ventana con la que macOS pide permiso.
const SERVICE: &str = "rFirma";

/// Las contraseñas genéricas de rFirma en un llavero de macOS.
pub struct MacosKeychain {
    keychain: SecKeychain,
}

impl MacosKeychain {
    /// El llavero predeterminado de la persona, que suele ser el de inicio de sesión.
    pub fn new() -> Result<Self, KeyringError> {
        SecKeychain::default()
            .map(Self::within)
            .map_err(|error| classify(error.code()))
    }

    fn within(keychain: SecKeychain) -> Self {
        Self { keychain }
    }

    // Localiza la contraseña sin leerla, así que macOS no pide permiso.
    fn item_of(&self, entry: &KeyringEntry) -> Result<SecKeychainItem, i32> {
        let mut item = ptr::null_mut();
        self.find(entry, ptr::null_mut(), ptr::null_mut(), &mut item)?;
        Ok(unsafe { SecKeychainItem::wrap_under_create_rule(item) })
    }

    fn secret_of(&self, entry: &KeyringEntry) -> Result<ProtectedSecret, i32> {
        let mut length = 0;
        let mut data = ptr::null_mut();
        self.find(entry, &mut length, &mut data, ptr::null_mut())?;
        Ok(unsafe { taken_from(data, length) })
    }

    fn add_or_replace(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), i32> {
        self.keychain
            .add_generic_password(SERVICE, entry.name(), secret.as_bytes())
            .or_else(|error| match error.code() {
                DUPLICATE_ITEM => self
                    .item_of(entry)
                    .map_err(Error::from_code)?
                    .set_password(secret.as_bytes()),
                _ => Err(error),
            })
            .map_err(|error| error.code())
    }

    fn delete(&self, entry: &KeyringEntry) -> Result<(), i32> {
        let item = self.item_of(entry)?;
        succeeded(unsafe { SecKeychainItemDelete(item.as_concrete_TypeRef()) })
    }

    fn find(
        &self,
        entry: &KeyringEntry,
        length: *mut u32,
        data: *mut *mut c_void,
        item: *mut SecKeychainItemRef,
    ) -> Result<(), i32> {
        let account = entry.name();
        succeeded(unsafe {
            SecKeychainFindGenericPassword(
                self.keychain.as_CFTypeRef(),
                SERVICE.len() as u32,
                SERVICE.as_ptr().cast(),
                account.len() as u32,
                account.as_ptr().cast(),
                length,
                data,
                item,
            )
        })
    }
}

fn succeeded(status: i32) -> Result<(), i32> {
    if status == 0 {
        Ok(())
    } else {
        Err(status)
    }
}

fn unless_missing<T>(outcome: Result<T, i32>) -> Result<Option<T>, KeyringError> {
    match outcome {
        Ok(found) => Ok(Some(found)),
        Err(ITEM_NOT_FOUND) => Ok(None),
        Err(status) => Err(classify(status)),
    }
}

fn classify(status: i32) -> KeyringError {
    match status {
        USER_CANCELED | AUTH_FAILED => KeyringError::AccessDenied,
        INTERACTION_NOT_ALLOWED | INTERACTION_REQUIRED => KeyringError::KeyNotDelivered,
        _ => KeyringError::NoKeyring,
    }
}

unsafe fn taken_from(data: *mut c_void, length: u32) -> ProtectedSecret {
    if data.is_null() {
        return ProtectedSecret::new(b"");
    }
    let bytes = std::slice::from_raw_parts_mut(data.cast::<u8>(), length as usize);
    let secret = ProtectedSecret::new(&*bytes);
    bytes.zeroize();
    SecKeychainItemFreeContent(ptr::null_mut(), data);
    secret
}

impl NamedSecrets for MacosKeychain {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        let read = DIALOGS.run_retrying_if_turned_off(|| self.secret_of(entry));
        Ok(unless_missing(read)?.filter(|secret| !secret.is_empty()))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        DIALOGS
            .run_retrying_if_turned_off(|| self.add_or_replace(entry, secret))
            .map_err(classify)
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        let deleted = DIALOGS.run_retrying_if_turned_off(|| self.delete(entry));
        unless_missing(deleted).map(|_| ())
    }
}

#[cfg(test)]
mod tests;
