//! `WindowsCredentialManager`: cada secreto de rFirma en una credencial genérica del Administrador de credenciales de Windows (ADR-0034, ADR-0035).

use std::ptr;

use windows_sys::Win32::Foundation::ERROR_NOT_FOUND;
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

use crate::identity::domain::keyring::{KeyringEntry, KeyringError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::NamedSecrets;

const PREFIX: &str = "rfirma/";

/// Las credenciales genéricas de rFirma en el Administrador de credenciales del usuario.
pub struct WindowsCredentialManager {
    prefix: String,
}

impl WindowsCredentialManager {
    /// El Administrador de credenciales del usuario: siempre está.
    pub fn new() -> Result<Self, KeyringError> {
        Ok(Self::under(PREFIX))
    }

    fn under(prefix: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
        }
    }

    fn target_of(&self, entry: &KeyringEntry) -> Vec<u16> {
        format!("{}{}", self.prefix, marking_capitals(entry.name()))
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }
}

/// Windows no distingue mayúsculas en el nombre de una credencial: cada una se marca con `^`.
fn marking_capitals(name: &str) -> String {
    let mut marked = String::with_capacity(name.len());
    for letter in name.chars() {
        if letter.is_uppercase() || letter == '^' {
            marked.push('^');
        }
        marked.push(letter);
    }
    marked
}

fn last_error_is_not_found() -> bool {
    std::io::Error::last_os_error().raw_os_error() == Some(ERROR_NOT_FOUND as i32)
}

impl NamedSecrets for WindowsCredentialManager {
    fn read(&self, entry: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        let target = self.target_of(entry);
        let mut credential: *mut CREDENTIALW = ptr::null_mut();
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
            return if last_error_is_not_found() {
                Ok(None)
            } else {
                Err(KeyringError::NoKeyring)
            };
        }
        let secret = unsafe {
            let read = &*credential;
            let blob: &[u8] = if read.CredentialBlob.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(read.CredentialBlob, read.CredentialBlobSize as usize)
            };
            let secret = ProtectedSecret::new(blob);
            CredFree(credential.cast());
            secret
        };
        Ok(Some(secret).filter(|secret| !secret.is_empty()))
    }

    fn save(&self, entry: &KeyringEntry, secret: &ProtectedSecret) -> Result<(), KeyringError> {
        let target = self.target_of(entry);
        let mut blob = secret.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_ptr().cast_mut(),
            CredentialBlobSize: u32::try_from(blob.len()).map_err(|_| KeyringError::NoKeyring)?,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..CREDENTIALW::default()
        };
        let written = unsafe { CredWriteW(&credential, 0) };
        zeroize::Zeroize::zeroize(&mut blob);
        if written == 0 {
            return Err(KeyringError::NoKeyring);
        }
        Ok(())
    }

    fn forget(&self, entry: &KeyringEntry) -> Result<(), KeyringError> {
        let target = self.target_of(entry);
        let deleted = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0;
        if deleted || last_error_is_not_found() {
            Ok(())
        } else {
            Err(KeyringError::NoKeyring)
        }
    }
}

#[cfg(test)]
mod tests;
