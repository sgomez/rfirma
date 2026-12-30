//! `MacosKeychain`: cada secreto de rFirma en una contraseña genérica del llavero predeterminado de macOS (ADR-0034, ADR-0040).

use std::ffi::c_void;
use std::ptr;

use core_foundation::base::TCFType;
use security_framework::os::macos::keychain::SecKeychain;
use security_framework::os::macos::keychain_item::SecKeychainItem;
use security_framework_sys::base::{
    errSecAuthFailed, errSecDuplicateItem, errSecItemNotFound, SecKeychainItemRef,
};
use security_framework_sys::keychain::SecKeychainFindGenericPassword;
use security_framework_sys::keychain_item::{SecKeychainItemDelete, SecKeychainItemFreeContent};
use zeroize::Zeroize;

use super::macos_store::dialogs::DIALOGS;
use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecrets;

/// Se lee en Acceso a Llaveros y en la ventana con la que macOS pide permiso.
const SERVICE: &str = "rFirma";

const ITEM_NOT_FOUND: i32 = errSecItemNotFound;
const USER_CANCELED: i32 = -128;
const AUTH_FAILED: i32 = errSecAuthFailed;
const INTERACTION_NOT_ALLOWED: i32 = -25308;
const INTERACTION_REQUIRED: i32 = -25315;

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

    /// Localiza la contraseña sin leerla, así que macOS no pide permiso.
    fn item_of(&self, entry: &KeyringEntry) -> Result<Option<SecKeychainItem>, KeyringError> {
        let mut item = ptr::null_mut();
        let status = self.find(entry, ptr::null_mut(), ptr::null_mut(), &mut item);
        Ok(unless_missing(status)?
            .map(|()| unsafe { SecKeychainItem::wrap_under_create_rule(item) }))
    }

    fn find(
        &self,
        entry: &KeyringEntry,
        length: *mut u32,
        data: *mut *mut c_void,
        item: *mut SecKeychainItemRef,
    ) -> i32 {
        let account = entry.name();
        unsafe {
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
        }
    }
}

fn unless_missing(status: i32) -> Result<Option<()>, KeyringError> {
    match status {
        0 => Ok(Some(())),
        ITEM_NOT_FOUND => Ok(None),
        _ => Err(classify(status)),
    }
}

fn classify(status: i32) -> KeyringError {
    match status {
        USER_CANCELED | AUTH_FAILED => KeyringError::AccessDenied,
        INTERACTION_NOT_ALLOWED | INTERACTION_REQUIRED => KeyringError::KeyNotDelivered,
        _ => KeyringError::NoKeyring,
    }
}

/// Copia el secreto que entrega el llavero y borra y libera el original.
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
        let mut length = 0;
        let mut data = ptr::null_mut();
        let status =
            DIALOGS.able_to_ask(|| self.find(entry, &mut length, &mut data, ptr::null_mut()));
        Ok(unless_missing(status)?
            .map(|()| unsafe { taken_from(data, length) })
            .filter(|secret| !secret.is_empty()))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let added = self
            .keychain
            .add_generic_password(SERVICE, entry.name(), secret.as_bytes());
        match added {
            Err(error) if error.code() == errSecDuplicateItem => self
                .item_of(entry)?
                .ok_or(KeyringError::NoKeyring)?
                .set_password(secret.as_bytes()),
            done => done,
        }
        .map_err(|error| classify(error.code()))
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        let Some(item) = self.item_of(entry)? else {
            return Ok(());
        };
        unless_missing(unsafe { SecKeychainItemDelete(item.as_concrete_TypeRef()) }).map(|_| ())
    }
}

#[cfg(test)]
mod tests;
