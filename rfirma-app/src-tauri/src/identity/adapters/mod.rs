//! Adaptadores de `identity`: todo lo que toca el mundo, incluidas las órdenes y las vistas de Tauri.

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod dnie;
pub mod failures;
pub mod folder;
#[cfg(target_os = "macos")]
pub mod keychain_dialogs;
#[cfg(target_os = "linux")]
pub mod keyring;
#[cfg(target_os = "macos")]
pub mod macos_keychain;
#[cfg(target_os = "macos")]
pub mod macos_status;
#[cfg(target_os = "macos")]
pub mod macos_store;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub mod pcsc;
pub mod pkcs11;
pub mod readers;
pub mod sealed_secrets;
pub mod tauri;
pub mod views;
#[cfg(windows)]
pub mod windows_credential_manager;
#[cfg(windows)]
pub mod windows_store;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod with_the_dnie;

/// El llavero del escritorio de esta plataforma.
#[cfg(target_os = "linux")]
pub use keyring::RealKeyring as DesktopKeyring;
/// El llavero del escritorio de esta plataforma.
#[cfg(target_os = "macos")]
pub use macos_keychain::MacosKeychain as DesktopKeyring;
/// El llavero del escritorio de esta plataforma.
#[cfg(windows)]
pub use windows_credential_manager::WindowsCredentialManager as DesktopKeyring;

/// El llavero del escritorio por el PIN del Almacén de rFirma.
pub fn keyring_with_the_pin() -> crate::identity::ports::KeyringFactory {
    std::sync::Arc::new(|| Ok(Box::new(DesktopKeyring::new()?)))
}

/// Los secretos con nombre, en ese fichero cifrado con una clave del llavero del escritorio.
pub fn named_secrets(file: std::path::PathBuf) -> crate::identity::ports::NamedSecretsFactory {
    let keyring = std::sync::Arc::new(|| Ok(Box::new(DesktopKeyring::new()?) as _));
    sealed_secrets::sealed_in(file, keyring)
}

/// Una consulta puntual a los lectores; `None`, si PC/SC no responde.
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub use pcsc::survey_readers;
/// El vigilante de lectores de esta plataforma.
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub use pcsc::PcscReaderWatch as DesktopReaderWatch;
/// Una consulta puntual a los lectores; sin PC/SC en esta plataforma, nunca hay respuesta.
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn survey_readers() -> Option<Vec<crate::identity::domain::readers::Reader>> {
    None
}
/// Si esta plataforma habla con PC/SC.
pub const SPEAKS_PCSC: bool = cfg!(any(target_os = "linux", windows, target_os = "macos"));

/// El vigilante de lectores de esta plataforma.
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub use readers::UnavailableReaderWatch as DesktopReaderWatch;

/// El token de esta plataforma.
#[cfg(target_os = "macos")]
pub type DesktopToken = with_the_dnie::WithTheDnie<macos_store::MacosToken>;
/// El token de esta plataforma.
#[cfg(target_os = "linux")]
pub type DesktopToken = with_the_dnie::WithTheDnie<pkcs11::RealToken>;
/// El token de esta plataforma.
#[cfg(windows)]
pub use windows_store::WindowsToken as DesktopToken;

/// El token de esta plataforma, con el lector del DNIe en Linux y macOS.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn desktop_token() -> DesktopToken {
    DesktopToken::default()
}
/// El token de esta plataforma.
#[cfg(windows)]
pub fn desktop_token() -> DesktopToken {
    DesktopToken
}

/// Los almacenes de certificados de esta plataforma.
#[cfg(target_os = "macos")]
pub fn desktop_stores() -> Vec<crate::identity::domain::store::Store> {
    with_the_dnie::and_the_dnie_store(macos_store::from_environment())
}
/// Los almacenes de certificados de esta plataforma.
#[cfg(target_os = "linux")]
pub fn desktop_stores() -> Vec<crate::identity::domain::store::Store> {
    with_the_dnie::and_the_dnie_store(pkcs11::stores::from_environment())
}
/// Los almacenes de certificados de esta plataforma.
#[cfg(windows)]
pub use windows_store::from_environment as desktop_stores;

/// El DNIe que ve el lector de esta plataforma; solo Linux y macOS lo leen con rdnie.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn this_dnie() -> crate::identity::domain::seen_dnie::DnieInTheReader {
    dnie::seen_dnie(&dnie::PcscCard)
}
/// El DNIe que ve el lector de esta plataforma; solo Linux y macOS lo leen con rdnie.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn this_dnie() -> crate::identity::domain::seen_dnie::DnieInTheReader {
    crate::identity::domain::seen_dnie::DnieInTheReader::Absent
}

/// La versión de rdnie compilada; sin ella en Windows.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub const RDNIE_VERSION: &str = dnie::RDNIE_VERSION;
/// La versión de rdnie compilada; sin ella en Windows.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub const RDNIE_VERSION: &str = "no incluido";

#[cfg(all(test, target_os = "linux"))]
mod tests;
