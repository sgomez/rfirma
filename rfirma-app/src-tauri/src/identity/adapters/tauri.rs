//! Las órdenes de identidad: listar los certificados, el de por defecto en las sedes, leer el estado de los lectores e instalar o quitar un `.p12`.

use tauri::State;

use crate::identity::IdentityRoot;
use crate::signing::SigningRoot;

use super::views::{CertificateView, ReaderStatusView, SiteDefaultView};
use crate::crossing::Failure;
use crate::identity::application::certificates::PasswordPrompt;
use crate::identity::domain::keyring::KeyringError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::{Keyring, OriginWindow};

/// El llavero que no se usa cuando instalar y quitar es cosa del sistema.
struct SystemManaged;

impl Keyring for SystemManaged {
    fn pin(&self) -> Result<ProtectedSecret, KeyringError> {
        Err(KeyringError::NoKeyring)
    }

    fn create_pin(&self) -> Result<ProtectedSecret, KeyringError> {
        Err(KeyringError::NoKeyring)
    }
}

fn keyring_for_installing(
    identity: &IdentityRoot,
) -> Result<Box<dyn Keyring + Send + Sync>, KeyringError> {
    if identity.token.installs_in_the_system() {
        return Ok(Box::new(SystemManaged));
    }
    (identity.keyring)()
}

/// Certificados de los tokens conectados.
#[tauri::command(async)]
pub fn list_certificates(
    identity: State<'_, IdentityRoot>,
) -> Result<Vec<CertificateView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(crate::identity::application::certificates::listed_rows(
            identity.token.as_ref(),
            &identity.all_stores(),
            identity.installed_certificates(),
            &identity.listed,
            &identity.installed_copies,
            identity.memory.as_ref(),
            &identity.last_listing,
        )?
        .into_iter()
        .map(CertificateView::from)
        .collect())
    })
}

/// Al recuperar el foco la ventana principal: lista solo los almacenes que no son de tarjeta (ADR-0048).
#[tauri::command(async)]
pub fn list_certificates_other_than_cards(
    identity: State<'_, IdentityRoot>,
) -> Result<Vec<CertificateView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(identity
            .card_listing()
            .relisted_other_than_cards()?
            .into_iter()
            .map(CertificateView::from)
            .collect())
    })
}

/// El certificado por defecto en las sedes: ninguno, el encontrado o uno guardado que no se encuentra (ADR-0010).
#[tauri::command(async)]
pub fn read_site_default_certificate(
    identity: State<'_, IdentityRoot>,
) -> Result<SiteDefaultView, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(
            crate::identity::application::certificates::site_default_in(&identity.card_listing())
                .into(),
        )
    })
}

/// Pone por defecto en las sedes un certificado utilizable del último listado.
#[tauri::command(async)]
pub fn choose_site_default_certificate(
    id: String,
    identity: State<'_, IdentityRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        let chosen = identity.chosen(&id)?;
        Ok(identity
            .memory
            .remember_the_site_default(chosen.reference())?)
    })
}

/// Quita el certificado por defecto en las sedes, se encuentre o no.
#[tauri::command(async)]
pub fn forget_site_default_certificate(identity: State<'_, IdentityRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(identity.memory.forget_the_site_default()?))
}

/// El último estado anunciado de los lectores, para la ventana que se monta después del anuncio (ADR-0048).
#[tauri::command]
pub fn read_card_readers(identity: State<'_, IdentityRoot>) -> ReaderStatusView {
    identity.reader_now.status().into()
}

/// Abre el selector de fichero y, con el elegido, pide su contraseña e instala el `.p12`.
#[tauri::command(async)]
pub fn install_certificate(
    app_handle: tauri::AppHandle,
    identity: State<'_, IdentityRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<bool, Failure> {
    crate::crossing::unless_it_panics(|| {
        install_certificate_over(app_handle, &identity, &signing, OriginWindow::Main)
    })
}

/// Instala un `.p12` elegido por la persona, con el diálogo de su contraseña modal sobre `origin_window`.
pub fn install_certificate_over(
    app_handle: tauri::AppHandle,
    identity: &IdentityRoot,
    signing: &SigningRoot,
    origin_window: OriginWindow,
) -> Result<bool, Failure> {
    use tauri_plugin_dialog::DialogExt;

    let dialog = app_handle
        .dialog()
        .file()
        .add_filter("Certificado", &["p12", "pfx"]);
    let Some(chosen) = dialog.blocking_pick_file() else {
        return Ok(false);
    };
    let (file_name, pkcs12) = read_the_file(chosen)?;
    let keyring = keyring_for_installing(identity)?;

    super::failures::installed_unless_cancelled(
        crate::identity::application::certificates::install_pkcs12_asking_its_password(
            identity.token.as_ref(),
            identity.folder.as_ref(),
            keyring.as_ref(),
            identity.installed_certificates(),
            &pkcs12,
            &file_name,
            PasswordPrompt {
                prompter: identity.prompter.as_ref(),
                language: signing.configuration().language,
                origin_window,
            },
        ),
    )
}

/// Desinstala un certificado PKCS#12 previamente instalado.
#[tauri::command(async)]
pub fn remove_certificate(id: String, identity: State<'_, IdentityRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        let keyring = keyring_for_installing(&identity)?;
        Ok(
            crate::identity::application::certificates::remove_installed(
                identity.token.as_ref(),
                keyring.as_ref(),
                identity.memory.as_ref(),
                identity.installed_certificates(),
                &id,
                crate::identity::application::certificates::RemovalListing {
                    listed: &identity.listed,
                    installed_copies: &identity.installed_copies,
                    last: &identity.last_listing,
                },
            )?,
        )
    })
}

/// Vacía el Almacén de rFirma entero: solo se llama tras confirmarlo la persona, cuando el llavero perdió su PIN (ADR-0034).
#[tauri::command(async)]
pub fn empty_installed_store(identity: State<'_, IdentityRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(crate::identity::application::certificates::empty_the_store(
            identity.folder.as_ref(),
            identity.memory.as_ref(),
            identity.installed_certificates(),
        )?)
    })
}

/// El nombre del fichero elegido y sus bytes.
fn read_the_file(chosen: tauri_plugin_dialog::FilePath) -> Result<(String, Vec<u8>), Failure> {
    let unreadable = |detail: String| {
        Failure::from(crate::identity::domain::error::TokenError::new(
            crate::identity::domain::error::Situation::Pkcs12Unreadable,
            detail,
        ))
    };
    let source = chosen
        .into_path()
        .map_err(|error| unreadable(error.to_string()))?;
    let file_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::read(&source).map_err(|error| unreadable(error.to_string()))?;
    Ok((file_name, bytes))
}
