//! Las órdenes de la ronda de firmas: si un documento se puede compartir, crear la ronda con su avance, abrir el programa de correo con el mensaje y abrir la ronda de un enlace, con su documento y quién es la persona, y la lista de las recordadas.

use tauri::{Emitter as _, Manager as _};

use super::versions::BridgeVersions;
use super::views::{
    CreatedRoundView, RememberedRoundView, RoundParticipantView, RoundProgressView, RoundView,
};
use crate::crossing::Failure;
use crate::documents::domain::document::Document;
use crate::documents::DocumentsRoot;
use crate::identity::IdentityRoot;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::mail::mail_to_nobody;
use crate::rounds::domain::round::NewRound;
use crate::rounds::{Ownership, RoundsRoot};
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

/// Abre la firma conjunta del enlace que haya en el texto pegado y cuenta cómo va; no reserva ni firma nada.
#[tauri::command(async)]
pub fn open_round(text: String, app_handle: tauri::AppHandle) -> Result<RoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let signing = app_handle.state::<SigningRoot>();
        let (id, round) = app_handle
            .state::<RoundsRoot>()
            .open(&text, &BridgeVersions(&signing.isolate))?;
        Ok(RoundView::of(id, &round))
    })
}

/// Los bytes de la última versión del documento de una firma conjunta abierta, que no pasa por el disco.
#[tauri::command(async)]
pub fn read_round_document(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<tauri::ipc::Response, Failure> {
    crate::crossing::unless_it_panics(|| {
        let round = app_handle.state::<RoundsRoot>().opened.get(&id)?;
        Ok(tauri::ipc::Response::new(round.standing.latest.clone()))
    })
}

/// Quién es la persona en una firma conjunta abierta con ese certificado, propuesta o la que haya elegido.
#[tauri::command(async)]
pub fn round_participant(
    id: String,
    certificate: String,
    chosen: Option<usize>,
    app_handle: tauri::AppHandle,
) -> Result<RoundParticipantView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let certificate = app_handle.state::<IdentityRoot>().chosen(&certificate)?;
        let rounds = app_handle.state::<RoundsRoot>();
        Ok(rounds.participant(&id, &certificate, chosen)?.into())
    })
}

/// Las firmas conjuntas que recuerda este equipo, primero las que esperan la firma de la persona.
#[tauri::command(async)]
pub fn list_rounds(app_handle: tauri::AppHandle) -> Result<Vec<RememberedRoundView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let rounds = app_handle.state::<RoundsRoot>().remembered.list();
        Ok(rounds.into_iter().map(Into::into).collect())
    })
}

/// Vuelve a abrir una firma conjunta de la lista, sin su mensaje.
#[tauri::command(async)]
pub fn open_remembered_round(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<RoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let signing = app_handle.state::<SigningRoot>();
        let (id, round) = app_handle
            .state::<RoundsRoot>()
            .open_again(&id, &BridgeVersions(&signing.isolate))?;
        Ok(RoundView::of(id, &round))
    })
}

/// Lo que lleva el mensaje de una firma conjunta que organiza la persona, para volver a darlo.
#[tauri::command(async)]
pub fn share_round_again(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<CreatedRoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let rounds = app_handle.state::<RoundsRoot>();
        Ok(rounds.remembered.to_share_again(&id)?.into())
    })
}

/// Quita de la lista una firma conjunta que organiza otra persona, con su enlace.
#[tauri::command(async)]
pub fn forget_round(id: String, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(app_handle.state::<RoundsRoot>().forget(&id)?))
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
