//! Las órdenes de la ronda de firmas: compartir un documento y crear la ronda, el correo, la sesión de Google y el cliente propio, abrir y releer una ronda, las recordadas y su consulta, quién es la persona, ver cómo queda su firma, firmar, comprobarla, guardar el PDF final y dejar de compartirla.

use std::io::Read as _;
use std::sync::Arc;

use tauri::{Emitter as _, Manager as _};

use super::following::check_for_the_main_window;
use super::versions::BridgeVersions;
use super::views::{
    checked_rounds, CheckedRoundView, CreatedRoundView, GoogleSessionView, RememberedRoundView,
    RoundParticipantView, RoundProgressView, RoundSharingView, RoundSigningProgressView,
    RoundSigningView, RoundView,
};
use crate::crossing::Failure;
use crate::documents::adapters::views::OpenedDocumentView;
use crate::documents::domain::document::Document;
use crate::documents::DocumentsRoot;
use crate::identity::IdentityRoot;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::CLIENT_FILE_LIMIT;
use crate::rounds::domain::mail::mail_to_nobody;
use crate::rounds::domain::round::NewRound;
use crate::rounds::{organizer_as_asked, GoogleSession, Outcome, Ownership, RoundsRoot, Sharing};
use crate::signing::adapters::orders::SigningOrder;
use crate::signing::domain::catalog::translated;
use crate::signing::domain::VisibleContent;
use crate::signing::SigningRoot;

/// Nombre del evento con el que sale cada paso de la creación de una ronda.
pub const ROUND_PROGRESS: &str = "round-progress";

/// Nombre del evento con el que sale cada paso de la firma en una ronda.
pub const ROUND_SIGNING_PROGRESS: &str = "round-signing-progress";

/// Cómo organizaría la persona una firma conjunta de este documento, cuánto ocupa y cuánto puede ocupar, o nada si no se puede compartir; sin asa, el que se acaba de firmar.
#[tauri::command(async)]
pub fn round_organizer(
    document: Option<String>,
    app_handle: tauri::AppHandle,
) -> Result<Option<RoundSharingView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(shareable(document, &app_handle)?.sharing.map(Into::into))
    })
}

/// Crea la firma conjunta del documento con esos invitados, firmando quien organiza o no según se pida, y cuenta cada paso por `round-progress`; sin asa, del que se acaba de firmar.
#[tauri::command(async)]
pub fn create_round(
    document: Option<String>,
    guests: Vec<String>,
    organizer_signs: bool,
    app_handle: tauri::AppHandle,
) -> Result<CreatedRoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let shareable = shareable(document, &app_handle)?;
        let organizer = shareable.sharing.map(|sharing| sharing.organizer);
        let organizer = organizer_as_asked(organizer, organizer_signs)?;
        let round = NewRound::of(
            &shareable.pdf,
            &shareable.name,
            organizer.as_deref(),
            &guests,
        )?;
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

/// La dirección de la cuenta de Google con la sesión iniciada.
#[tauri::command(async)]
pub fn read_google_account_email(app_handle: tauri::AppHandle) -> Result<String, Failure> {
    crate::crossing::unless_it_panics(|| Ok(app_handle.state::<RoundsRoot>().account_email()?))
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
pub fn cancel_google_sign_in(app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        session(&app_handle).cancel_sign_in();
        Ok(())
    })
}

/// Cierra la sesión de Google: la borra de este equipo y la revoca.
#[tauri::command(async)]
pub fn sign_out_of_google(app_handle: tauri::AppHandle) -> Result<GoogleSessionView, Failure> {
    crate::crossing::unless_it_panics(|| Ok(session(&app_handle).sign_out()?.into()))
}

/// El identificador del cliente de Google propio, si hay uno puesto.
#[tauri::command(async)]
pub fn read_own_google_client(app_handle: tauri::AppHandle) -> Result<Option<String>, Failure> {
    crate::crossing::unless_it_panics(|| Ok(session(&app_handle).own_client_id()))
}

/// Elige con el diálogo del sistema el JSON de un cliente propio, lo pone y cierra la sesión; devuelve su identificador, o nada si no se elige ninguno.
#[tauri::command(async)]
pub fn choose_own_google_client(app_handle: tauri::AppHandle) -> Result<Option<String>, Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_dialog::DialogExt;

        let dialog = app_handle.dialog().file().add_filter("JSON", &["json"]);
        let Some(chosen) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let session = session(&app_handle);
        session.use_own_client(&start_of(chosen)?)?;
        Ok(session.own_client_id())
    })
}

/// Quita el cliente de Google propio, cierra la sesión y dice cómo queda.
#[tauri::command(async)]
pub fn remove_own_google_client(
    app_handle: tauri::AppHandle,
) -> Result<GoogleSessionView, Failure> {
    crate::crossing::unless_it_panics(|| Ok(session(&app_handle).forget_own_client()?.into()))
}

/// El principio del fichero, uno más de lo que se admite para que se note si sobra; el fallo no dice la ruta.
fn start_of(chosen: tauri_plugin_dialog::FilePath) -> Result<Vec<u8>, RoundError> {
    let unreadable = || {
        RoundError::new(
            Situation::ClientFileInvalid,
            "no se ha podido leer el fichero",
        )
    };
    let path = chosen.into_path().map_err(|_| unreadable())?;
    let file = std::fs::File::open(path).map_err(|_| unreadable())?;
    let mut start = Vec::new();
    file.take(CLIENT_FILE_LIMIT as u64 + 1)
        .read_to_end(&mut start)
        .map_err(|_| unreadable())?;
    Ok(start)
}

fn session(app: &tauri::AppHandle) -> Arc<GoogleSession> {
    app.state::<Arc<GoogleSession>>().inner().clone()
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

/// Vuelve a leer una firma conjunta abierta y cuenta cómo va ahora.
#[tauri::command(async)]
pub fn look_at_round(id: String, app_handle: tauri::AppHandle) -> Result<RoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let signing = app_handle.state::<SigningRoot>();
        let (id, round) = app_handle
            .state::<RoundsRoot>()
            .look_again(&id, &BridgeVersions(&signing.isolate))?;
        Ok(RoundView::of(id, &round))
    })
}

/// La firma visible sobre la última versión de una firma conjunta abierta, cuya asa va en `document`, sin tomar el turno ni pedir el PIN.
#[tauri::command(async)]
pub fn preview_round_signature(
    order: SigningOrder,
    app_handle: tauri::AppHandle,
) -> Result<tauri::ipc::Response, Failure> {
    crate::crossing::unless_it_panics(|| {
        let round = app_handle
            .state::<RoundsRoot>()
            .opened
            .get(&order.document)?;
        let chosen = app_handle
            .state::<IdentityRoot>()
            .chosen(&order.certificate)?;
        Ok(tauri::ipc::Response::new(
            app_handle.state::<SigningRoot>().previewed(
                &round.standing.latest,
                &chosen,
                &order.choice()?,
            )?,
        ))
    })
}

/// Quién es la persona en una firma conjunta abierta, con certificado o sin él.
#[tauri::command(async)]
pub fn round_participant(
    id: String,
    certificate: Option<String>,
    chosen: Option<usize>,
    app_handle: tauri::AppHandle,
) -> Result<RoundParticipantView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let identity = app_handle.state::<IdentityRoot>();
        let certificate = certificate.map(|one| identity.chosen(&one)).transpose()?;
        let rounds = app_handle.state::<RoundsRoot>();
        let round = rounds.opened.get(&id)?;
        Ok(rounds
            .participant(&round, certificate.as_ref(), chosen)
            .into())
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

/// Consulta ya las firmas conjuntas que recuerda este equipo, o se une a la consulta en marcha, y dice cómo ha ido con cada una.
#[tauri::command(async)]
pub fn check_rounds(app_handle: tauri::AppHandle) -> Result<Vec<CheckedRoundView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(checked_rounds(&check_for_the_main_window(&app_handle)))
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

/// Lo que lleva el mensaje de una firma conjunta abierta o que organiza la persona, para volver a darlo.
#[tauri::command(async)]
pub fn share_round_again(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<CreatedRoundView, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(app_handle.state::<RoundsRoot>().share_again(&id)?.into())
    })
}

/// Deja de compartir una firma conjunta: borra su carpeta del Drive de quien organiza y la olvida.
#[tauri::command(async)]
pub fn stop_sharing_round(id: String, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(app_handle.state::<RoundsRoot>().stop_sharing(&id)?))
}

/// Quita de la lista una firma conjunta que organiza otra persona o que ya no se comparte, con su enlace.
#[tauri::command(async)]
pub fn forget_round(id: String, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(app_handle.state::<RoundsRoot>().forget(&id)?))
}

/// Firma en una firma conjunta abierta, cuya asa va en `document`, y cuenta cada paso por `round-signing-progress`; el PIN se pide con el turno ya tomado.
#[tauri::command(async)]
pub fn sign_round(
    order: SigningOrder,
    chosen: Option<usize>,
    app_handle: tauri::AppHandle,
) -> Result<RoundSigningView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let id = &order.document;
        let choice = order.choice()?;
        let signing = app_handle.state::<SigningRoot>();
        let identity = app_handle.state::<IdentityRoot>();
        let certificate = identity.chosen(&order.certificate)?;
        let _ = signing.memory.remember_visible_signature(
            Some(&VisibleContent::from(&order.content)),
            order.with_rubric,
        );
        let rounds = app_handle.state::<RoundsRoot>();
        let outcome = rounds.sign(
            id,
            &BridgeVersions(&signing.isolate),
            &|round| rounds.participant(round, Some(&certificate), chosen),
            &|step| {
                let step = RoundSigningProgressView {
                    id: id.clone(),
                    step: step.into(),
                };
                let _ = app_handle.emit(ROUND_SIGNING_PROGRESS, step);
            },
            &|version| {
                signing.signed_as_incremental_revision(
                    version,
                    &certificate,
                    &choice,
                    &identity.signer(),
                )
            },
        )?;
        if outcome == Outcome::Signed {
            identity.remember_the_certificate(certificate.reference());
        }
        told(id, outcome, &app_handle)
    })
}

/// Deja de esperar el turno de una firma conjunta; `sign_round` contesta cuando el turno ya está libre.
#[tauri::command(async)]
pub fn cancel_round_signing(id: String, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(app_handle.state::<RoundsRoot>().stop_waiting(&id)?))
}

/// Comprueba si cuenta la firma que no se sabía si había llegado a una firma conjunta.
#[tauri::command(async)]
pub fn check_round_signature(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<RoundSigningView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let signing = app_handle.state::<SigningRoot>();
        let outcome = app_handle
            .state::<RoundsRoot>()
            .check_the_signature(&id, &BridgeVersions(&signing.isolate))?;
        told(&id, outcome, &app_handle)
    })
}

fn told(id: &str, outcome: Outcome, app: &tauri::AppHandle) -> Result<RoundSigningView, Failure> {
    let round = app.state::<RoundsRoot>().opened.get(id)?;
    Ok(RoundSigningView {
        outcome: outcome.into(),
        round: RoundView::of(id.to_owned(), &round),
    })
}

/// Pregunta dónde guardar el PDF de una firma conjunta que han firmado todos y lo deja ahí, abierto tras su asa; nada si se cerró el diálogo.
#[tauri::command(async)]
pub fn save_round_document(
    id: String,
    app_handle: tauri::AppHandle,
) -> Result<Option<OpenedDocumentView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let signing = app_handle.state::<SigningRoot>();
        let documents = app_handle.state::<DocumentsRoot>();
        let saved = app_handle.state::<RoundsRoot>().save_signed_by_all(
            &id,
            &BridgeVersions(&signing.isolate),
            |name, pdf| documents.save_a_copy(name, pdf).map_err(Failure::from),
        )?;
        Ok(saved.map(OpenedDocumentView::from))
    })
}

struct Shareable {
    name: String,
    pdf: Vec<u8>,
    sharing: Option<Sharing>,
}

fn shareable(document: Option<String>, app: &tauri::AppHandle) -> Result<Shareable, Failure> {
    let signing = app.state::<SigningRoot>();
    let document = the_document(document, app)?;
    let pdf = signing
        .files
        .read(document.reading_path())
        .map_err(crate::documents::domain::error::DocumentError::Unreadable)?;
    let sharing = crate::rounds::sharing_of(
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
        sharing,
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
