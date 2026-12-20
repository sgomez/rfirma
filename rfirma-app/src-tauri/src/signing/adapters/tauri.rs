//! Las órdenes de firma local: el ciclo, la previsualización, la esquina PAdES, la configuración y las consultas de firmas del documento (no registradas, previas y de lo firmado).

use tauri::{Manager as _, State};

use crate::documents::DocumentsRoot;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::IdentityRoot;
use crate::signing::SigningRoot;

use super::memory::Memory;
use super::orders::{PlacementOrder, SigningOrder};
use super::views::{
    ConfigurationView, PreviousSignaturesReportView, RememberedVisibleSignatureView,
};
use crate::crossing::Failure;
use crate::documents::adapters::views::SignedDocumentView;
use crate::identity::adapters::views::SecretView;
use crate::identity::domain::certificate::TokenCertificate;
use crate::signing::application::session::DocumentToSign;
use crate::signing::domain::config::SigningChoice;
use crate::signing::domain::VisibleContent;

/// Prefirma: cruza la frontera y deja el ciclo abierto.
#[tauri::command]
pub fn begin_signing(
    order: SigningOrder,
    identity: State<'_, IdentityRoot>,
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<SecretView, Failure> {
    let (document, chosen, choice) = what_is_ordered(&order, &identity, &documents)?;
    remember_the_visible_signature_ordered(&order, &signing.memory);
    Ok(crate::signing::application::session::begin(
        signing.files.as_ref(),
        document,
        &chosen,
        &choice,
        &identity.signer(),
        &signing.isolate,
        &signing.session,
    )?
    .into())
}

/// El modelo, la frase y «Con rúbrica» de la orden se recuerdan en la prefirma, antes de abrir el ciclo.
fn remember_the_visible_signature_ordered(order: &SigningOrder, memory: &Memory) {
    let content = VisibleContent::from(&order.content);
    let _ = memory.remember_visible_signature(Some(&content), order.with_rubric);
}

/// Firma en el token con la clave privada (ADR-0001).
#[tauri::command(async)]
pub fn sign_with_pin(pin: String, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let identity = app_handle.state::<IdentityRoot>();
        let signing = app_handle.state::<SigningRoot>();
        crate::site::adapters::window::with_the_desk(&app_handle, |desk, live| {
            signed_with_the_secret(&identity, &signing, desk, live, &pin)
        })
    })
}

/// La única puerta del PIN: cierra el lote consentido o la firma contra el servidor trifásico, o firma el ciclo abierto.
pub fn signed_with_the_secret(
    identity: &IdentityRoot,
    signing: &SigningRoot,
    desk: &crate::site::SiteDesk<'_>,
    live: &crate::site::LiveErrand,
    pin: &str,
) -> Result<(), Failure> {
    let pin = ProtectedSecret::new(pin.as_bytes());
    let signer = identity.signer();
    let prompter = signing.prompter.as_ref();
    let language = signing.configuration().language;

    let Some(certificate) = live.the_certificate_awaiting_the_secret() else {
        return super::prompted_secret::signed_on_the_token(
            &signer,
            &signing.session,
            prompter,
            language,
            &pin,
            origin_window_of(live),
        );
    };
    super::prompted_secret::batch_signed_with_one_secret(
        &signer,
        &certificate,
        prompter,
        language,
        &pin,
        |secret| crate::site::the_pending_signature_signed(desk, live, secret),
    )
}

/// De qué ventana viene el PIN: la de sede si hay un trámite abierto, si no la principal.
fn origin_window_of(live: &crate::site::LiveErrand) -> crate::identity::ports::OriginWindow {
    if live.current().is_some() {
        crate::identity::ports::OriginWindow::Site
    } else {
        crate::identity::ports::OriginWindow::Main
    }
}

/// Postfirma: comprueba el sello, ensambla el PDF y lo deja caer donde se eligió.
#[tauri::command]
pub fn finish_signing(
    destination: Option<String>,
    identity: State<'_, IdentityRoot>,
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<SignedDocumentView, Failure> {
    let signed = crate::signing::application::session::finish(&signing.isolate, &signing.session)?;
    let (landing, delivered) = documents.deliver(
        &signed.document,
        signed.completed.signed_document(),
        destination.as_deref(),
    )?;
    identity.remember_the_certificate(&signed.certificate);
    if documents.is_remembered(&signed.handle) {
        documents.note_signed(&landing, &signed.completed);
    }
    crate::signing::application::session::note_delivered(&signing.session, landing);
    Ok(delivered.into())
}

/// Cancela el ciclo de firma a medias.
#[tauri::command]
pub fn cancel_signing(signing: State<'_, SigningRoot>) {
    crate::signing::application::session::cancel(&signing.session);
}

/// Previsualización de la firma sobre el PDF sin firmar ni pedir PIN.
#[tauri::command(async)]
pub fn preview_signature(
    order: SigningOrder,
    identity: State<'_, IdentityRoot>,
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<tauri::ipc::Response, Failure> {
    crate::crossing::unless_it_panics(|| {
        let (document, chosen, choice) = what_is_ordered(&order, &identity, &documents)?;
        Ok(tauri::ipc::Response::new(
            crate::signing::application::preview::compose(
                signing.files.as_ref(),
                &document.document,
                &chosen,
                &choice,
                &signing.isolate,
            )?,
        ))
    })
}

fn what_is_ordered(
    order: &SigningOrder,
    identity: &IdentityRoot,
    documents: &DocumentsRoot,
) -> Result<(DocumentToSign, TokenCertificate, SigningChoice), Failure> {
    let document = documents.opened_document(&order.document)?;
    let chosen = identity.chosen(&order.certificate)?;
    Ok((
        DocumentToSign {
            handle: order.document.clone(),
            document,
        },
        chosen,
        order.choice()?,
    ))
}

/// Esquina inferior izquierda del recuadro en puntos PAdES.
#[tauri::command]
pub fn pades_lower_left(placement: PlacementOrder) -> Result<[i32; 2], Failure> {
    let placement = placement.placement()?;
    Ok([placement.rect.lower_left_x, placement.rect.lower_left_y])
}

/// Configuración guardada para la ventana de preferencias.
#[tauri::command]
pub fn read_configuration(
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> ConfigurationView {
    crate::signing::application::configuration::shown(
        &signing.configuration(),
        &documents.documents_folder,
    )
    .into()
}

/// Modelo, frase y «Con rúbrica» de la última firma visible configurada (ADR-0010).
#[tauri::command]
pub fn remembered_visible_signature(
    signing: State<'_, SigningRoot>,
) -> RememberedVisibleSignatureView {
    signing.memory.remembered_visible_signature().into()
}

/// Guarda la configuración elegida por el usuario.
#[tauri::command(async)]
pub fn write_configuration(
    configuration: ConfigurationView,
    signing: State<'_, SigningRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        let next = crate::signing::application::configuration::merged(
            &signing.configuration(),
            &configuration.into(),
        );
        Ok(signing.memory.remember_configuration(&next)?)
    })
}

/// Olvida los documentos recientes y el certificado usado.
#[tauri::command(async)]
pub fn forget_activity(signing: State<'_, SigningRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| Ok(signing.memory.forget_activity()?))
}

/// Firmas que ya trae el documento, con quién firmó y cuándo.
#[tauri::command(async)]
pub fn previous_signatures(
    document: String,
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
    app_handle: tauri::AppHandle,
) -> Result<PreviousSignaturesReportView, Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let document = documents.opened_document(&document)?;
        Ok(
            crate::signing::application::session::previous_signatures_in(
                signing.files.as_ref(),
                &signing.isolate,
                &document,
            )?
            .into(),
        )
    })
}

/// Firmas del documento que se acaba de firmar, la propia incluida.
#[tauri::command(async)]
pub fn signed_document_signatures(
    signing: State<'_, SigningRoot>,
) -> Result<PreviousSignaturesReportView, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(
            crate::signing::application::session::signed_document_signatures_in(
                signing.files.as_ref(),
                &signing.isolate,
                &signing.session,
            )?
            .into(),
        )
    })
}

#[cfg(test)]
mod tests;
