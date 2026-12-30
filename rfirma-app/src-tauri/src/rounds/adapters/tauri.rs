//! Las órdenes de la ronda de firmas: si un documento se puede compartir, crear la ronda con su avance, abrir el programa de correo con el mensaje y la sesión de Google de quien organiza.

use std::sync::Arc;

use tauri::{Emitter as _, Manager as _};

use super::views::{CreatedRoundView, GoogleSessionView, RoundProgressView};
use crate::crossing::Failure;
use crate::documents::domain::document::Document;
use crate::documents::DocumentsRoot;
use crate::identity::IdentityRoot;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::mail::mail_to_nobody;
use crate::rounds::domain::round::NewRound;
use crate::rounds::{GoogleSession, Ownership, RoundsRoot};
use crate::signing::domain::catalog::translated;
use crate::signing::SigningRoot;

/// Nombre del evento con el que sale cada paso de la creación de una ronda.
pub const ROUND_PROGRESS: &str = "round-progress";

/// El nombre con el que la persona organizaría una firma conjunta de este documento, o nada si no la puede iniciar; sin asa, el que se acaba de firmar.
#[tauri::command(async)]
pub fn round_organizer(
    document: Option<String>,
    app_handle: tauri::AppHandle,
) -> Result<Option<String>, Failure> {
    crate::crossing::unless_it_panics(|| Ok(shareable(document, &app_handle)?.organizer))
}

/// Crea la firma conjunta del documento con esos invitados y cuenta cada paso por `round-progress`; sin asa, del que se acaba de firmar.
#[tauri::command(async)]
pub fn create_round(
    document: Option<String>,
    guests: Vec<String>,
    app_handle: tauri::AppHandle,
) -> Result<CreatedRoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let shareable = shareable(document, &app_handle)?;
        let organizer = shareable.organizer.ok_or_else(|| {
            RoundError::new(
                Situation::NotReadyToShare,
                "sin una firma de la persona o sin sitio para mas",
            )
        })?;
        let round = NewRound::of(&shareable.pdf, &shareable.name, &organizer, &guests)?;
        let created = app_handle
            .state::<RoundsRoot>()
            .create(&round, &|progress| {
                let _ = app_handle.emit(ROUND_PROGRESS, RoundProgressView::from(progress));
            })?;
        Ok(created.into())
    })
}

/// Abre el programa de correo con el mensaje de la firma conjunta y sin destinatarios.
#[tauri::command(async)]
pub fn open_round_mail(
    subject: String,
    message: String,
    app_handle: tauri::AppHandle,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        app_handle
            .opener()
            .open_url(mail_to_nobody(&subject, &message), None::<&str>)
            .map_err(|_| Failure::new("unknown", "no se ha podido abrir el programa de correo"))
    })
}

/// Cómo está la sesión de Google de quien organiza.
#[tauri::command(async)]
pub fn read_google_session(app_handle: tauri::AppHandle) -> Result<GoogleSessionView, Failure> {
    crate::crossing::unless_it_panics(|| Ok(session(&app_handle).state().into()))
}

/// Inicia sesión en Google en el navegador y dice cómo queda; espera hasta que la persona acabe allí o se cancele, y cancelar no es un fallo.
#[tauri::command(async)]
pub fn sign_in_to_google(app_handle: tauri::AppHandle) -> Result<GoogleSessionView, Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let language = app_handle.state::<SigningRoot>().configuration().language;
        let goodbye = translated(language, "googleSignIn.backToRfirma", &[]);
        let state = session(&app_handle).sign_in(&goodbye, &|url| {
            app_handle
                .opener()
                .open_url(url, None::<&str>)
                .map_err(|_| {
                    RoundError::new(Situation::Unexpected, "no se ha podido abrir el navegador")
                })
        })?;
        Ok(state.into())
    })
}

/// Deja de esperar a que la persona acepte en el navegador.
#[tauri::command(async)]
pub fn cancel_google_sign_in(app_handle: tauri::AppHandle) {
    session(&app_handle).cancel_sign_in();
}

/// Cierra la sesión de Google: la borra de este equipo y la revoca.
#[tauri::command(async)]
pub fn sign_out_of_google(app_handle: tauri::AppHandle) -> Result<GoogleSessionView, Failure> {
    crate::crossing::unless_it_panics(|| Ok(session(&app_handle).sign_out()?.into()))
}

fn session(app: &tauri::AppHandle) -> Arc<GoogleSession> {
    app.state::<Arc<GoogleSession>>().inner().clone()
}

struct Shareable {
    name: String,
    pdf: Vec<u8>,
    organizer: Option<String>,
}

fn shareable(document: Option<String>, app: &tauri::AppHandle) -> Result<Shareable, Failure> {
    let signing = app.state::<SigningRoot>();
    let document = the_document(document, app)?;
    let pdf = signing
        .files
        .read(document.reading_path())
        .map_err(crate::documents::domain::error::DocumentError::Unreadable)?;
    let organizer = crate::rounds::organizer_of(
        &pdf,
        &signing.isolate,
        Ownership {
            certificates: &app.state::<IdentityRoot>().known_certificates(),
            just_signed: signing
                .signed_document()
                .is_ok_and(|landing| landing == document.reading_path()),
        },
    )?;
    Ok(Shareable {
        name: document.name().to_owned(),
        pdf,
        organizer,
    })
}

fn the_document(handle: Option<String>, app: &tauri::AppHandle) -> Result<Document, Failure> {
    match handle {
        Some(handle) => Ok(app.state::<DocumentsRoot>().opened_document(&handle)?),
        None => {
            let landing = app.state::<SigningRoot>().signed_document()?;
            Ok(Document::passing_through(landing))
        }
    }
}
