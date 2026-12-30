//! Adaptadores de `site`, todo lo que toca el mundo con las órdenes y vistas de Tauri, y qué almacenes de confianza usa cada plataforma: NSS en Linux, `CurrentUser\Root` en Windows y la confianza de la persona usuaria en macOS (ADR-0035, ADR-0040).

pub mod batch_services;
pub mod channel;
pub mod codec;
pub mod codec_relay;
pub mod codec_v1;
pub mod codec_v3;
pub mod cookies;
pub mod data_download;
pub mod desk;
pub mod frontier;
#[cfg(test)]
mod header_probe;
pub mod invoice_scheme;
pub mod invoice_view;
#[cfg(target_os = "macos")]
pub mod macos_trust;
pub mod nss;
pub mod panic;
pub mod readers;
pub mod relay;
pub mod scratch;
pub mod service;
pub mod servlets;
pub mod site_transport;
pub mod tauri;
pub mod tls;
pub mod trace;
pub mod transport;
pub mod triphase_server;
pub mod views;
pub mod window;
#[cfg(windows)]
pub mod windows_root;
pub mod xslt;

use std::path::Path;

use crate::identity::domain::browsers::NssOwner;
use crate::site::ports::TrustStores;

/// El almacén raíz del usuario de Windows, visto como un perfil más de los almacenes de confianza.
pub const SYSTEM_ROOT_STORE: &str = "cryptoapi:CurrentUser/Root";

/// Si el perfil es el almacén raíz del usuario de Windows y no un perfil NSS.
pub fn is_the_system_root_store(profile: &Path) -> bool {
    profile.as_os_str() == SYSTEM_ROOT_STORE
}

/// La confianza del dominio de la persona usuaria de macOS, vista como un perfil más.
pub const MACOS_USER_TRUST: &str = "trust-settings:user";

/// Si el perfil es la confianza de la persona usuaria de macOS y no un perfil NSS.
pub fn is_the_macos_user_trust(profile: &Path) -> bool {
    profile.as_os_str() == MACOS_USER_TRUST
}

/// Si la CA local vigente es de confianza en cada perfil, en el orden dado; la medición del panel de estado.
pub fn local_ca_trusted_in_each(
    store: &tls::LocalCaStore,
    profiles: &[std::path::PathBuf],
) -> Vec<bool> {
    crate::site::application::trust::measure_local_ca_trust(
        store,
        profiles,
        desktop_trust_stores().as_ref(),
    )
    .map(|readings| {
        readings
            .into_iter()
            .map(|reading| reading.trusted)
            .collect()
    })
    .unwrap_or_else(|_| vec![false; profiles.len()])
}

/// Los almacenes de confianza de esta plataforma.
#[cfg(target_os = "linux")]
pub fn desktop_trust_stores() -> Box<dyn TrustStores + Send + Sync> {
    Box::new(nss::NssTrustStores::new(
        crate::identity::adapters::pkcs11::RealNssHost,
    ))
}

/// Los almacenes de confianza de esta plataforma.
#[cfg(windows)]
pub fn desktop_trust_stores() -> Box<dyn TrustStores + Send + Sync> {
    Box::new(windows_root::WindowsUserStores)
}

/// Los perfiles NSS de esta persona, o ninguno si no se sabe cuál es su `HOME`.
#[cfg(target_os = "linux")]
pub fn trust_profiles() -> Vec<std::path::PathBuf> {
    trust_profile_owners()
        .into_iter()
        .map(|(profile, _)| profile)
        .collect()
}

/// Los perfiles NSS de esta persona con el dueño que les dio el descubrimiento.
#[cfg(target_os = "linux")]
pub fn trust_profile_owners() -> Vec<(std::path::PathBuf, NssOwner)> {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|home| crate::identity::adapters::pkcs11::stores::nss_stores(&home))
        .unwrap_or_default()
        .into_iter()
        .map(|store| (store.directory, store.owner))
        .collect()
}

/// Ningún perfil NSS de navegador: en Windows, la confianza vive en el almacén del sistema.
#[cfg(windows)]
pub fn trust_profile_owners() -> Vec<(std::path::PathBuf, NssOwner)> {
    Vec::new()
}

/// Ningún perfil NSS de navegador: en macOS, la confianza vive en la de la persona usuaria.
#[cfg(target_os = "macos")]
pub fn trust_profile_owners() -> Vec<(std::path::PathBuf, NssOwner)> {
    Vec::new()
}

/// Los almacenes de confianza de esta persona.
#[cfg(windows)]
pub use windows_root::trust_profiles;

/// Los almacenes de confianza de esta persona.
#[cfg(target_os = "macos")]
pub use macos_trust::trust_profiles;

/// Los almacenes de confianza de esta plataforma.
#[cfg(target_os = "macos")]
pub fn desktop_trust_stores() -> Box<dyn TrustStores + Send + Sync> {
    Box::new(macos_trust::MacosUserTrust)
}

/// Pone o quita el icono del Dock: el proceso de sede lo quita mientras su ventana está oculta, aunque siga sirviendo el canal (ADR-0024).
#[cfg(target_os = "macos")]
pub fn show_in_the_dock(app: &::tauri::AppHandle, visible: bool) {
    let _ = app.set_dock_visibility(visible);
}

/// Sin Dock fuera de macOS.
#[cfg(not(target_os = "macos"))]
pub fn show_in_the_dock(_: &::tauri::AppHandle, _: bool) {}

#[cfg(not(test))]
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Corto en las pruebas, para que las que esperan a que se pase no tarden lo que el de verdad.
#[cfg(test)]
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// El cliente de los servicios de la sede: límite al conectar, ninguno a la respuesta (ADR-0037) y las cookies de la operación (ADR-0038).
fn service_client(cookies: std::sync::Arc<cookies::OperationCookies>) -> reqwest::blocking::Client {
    built(service_client_builder(cookies))
}

fn service_client_builder(
    cookies: std::sync::Arc<cookies::OperationCookies>,
) -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .cookie_provider(cookies)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(None)
}

fn built(builder: reqwest::blocking::ClientBuilder) -> reqwest::blocking::Client {
    builder
        .build()
        .expect("el cliente HTTP se construye con parametros validos")
}

/// La línea de estado de una respuesta de error seguida de su cuerpo, como el `HttpError` del original.
fn rejection_detail(response: reqwest::blocking::Response) -> String {
    let status = response.status();
    match response.text() {
        Ok(body) if !body.trim().is_empty() => format!("{status}: {}", body.trim()),
        _ => status.to_string(),
    }
}

/// El detalle de una petición que no llegó: dice que el certificado del servidor no es de confianza cuando fue eso (ADR-0039).
fn send_failure(error: &reqwest::Error) -> String {
    match untrusted_server(error) {
        Some(server) => format!("el certificado del servidor {server} no es de confianza: {error}"),
        None => error.to_string(),
    }
}

/// El servidor cuyo certificado TLS el sistema no reconoce, si eso impidió la petición (ADR-0039).
fn untrusted_server(error: &reqwest::Error) -> Option<String> {
    is_untrusted_certificate(error).then(|| {
        error
            .url()
            .and_then(|url| url.host_str())
            .unwrap_or("desconocido")
            .to_owned()
    })
}

/// Los códigos con que Schannel rechaza una cadena que no llega a una raíz de confianza, que en
/// Windows ocupan el lugar del `certificate verify failed` de OpenSSL (ADR-0035).
const SCHANNEL_UNTRUSTED_CHAIN: [&str; 4] = [
    "Os { code: -2146893019,", // SEC_E_UNTRUSTED_ROOT
    "Os { code: -2146762487,", // CERT_E_UNTRUSTEDROOT
    "Os { code: -2146762486,", // CERT_E_CHAINING
    "Os { code: -2146869244,", // TRUST_E_CERT_SIGNATURE
];

/// Los códigos con que Security.framework rechaza esa misma cadena en macOS (ADR-0040).
const SECURITY_FRAMEWORK_UNTRUSTED_CHAIN: [&str; 5] = [
    "Error { code: -25318,", // errSecCreateChainFailed
    "Error { code: -67843,", // errSecNotTrusted
    "Error { code: -9807,",  // errSSLXCertChainInvalid
    "Error { code: -9812,",  // errSSLUnknownRootCert
    "Error { code: -9813,",  // errSSLNoRootCert
];

fn is_untrusted_certificate(error: &reqwest::Error) -> bool {
    let mut cause: Option<&dyn std::error::Error> = Some(error);
    while let Some(current) = cause {
        if current.to_string().contains("certificate verify failed") {
            return true;
        }
        let debug = format!("{current:?}");
        if SCHANNEL_UNTRUSTED_CHAIN
            .iter()
            .chain(&SECURITY_FRAMEWORK_UNTRUSTED_CHAIN)
            .any(|code| debug.contains(code))
        {
            return true;
        }
        cause = current.source();
    }
    false
}

fn is_rejection(status: reqwest::StatusCode) -> bool {
    status.is_client_error() || status.is_server_error()
}
