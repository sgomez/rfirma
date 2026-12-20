//! Trámite de sede: atención de la operación del canal, consentimiento y entrega de respuesta; sus verbos son lo único que llama una orden.

mod area;
mod closing;
pub mod desk;
mod download;
mod invoice_view;
mod open_with;
pub mod outcome;
mod pdf_password;
pub mod readers;
pub mod replies;
pub mod request;
mod server_signature;
pub mod state;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::site::domain::batch::build_local_result;
use crate::site::domain::protocol::{refuse_sha1_unless_allowed, AfirmaUrl, Refusal, SiteFilter};
use crate::site::domain::signing::SigningRefusal;

use crate::site::application::batch;
use crate::site::application::local_batch;
use crate::site::application::session::{self as signing};
use crate::site::ports::{FilterEngine, PolicyEngine};
use pdf_password::Unopened;

pub use crate::site::application::session::SiteRefusal;
pub use crate::site::ports::{
    Acknowledged, Acknowledgement, ChannelTransport, Inbox, ReplyHandle, Transport,
};
pub use area::{area_marked, AfterTheArea};
#[cfg(test)]
use closing::answer_before_closing_within;
pub use closing::{
    answer_before_closing, WindowAfterClosing, WINDOW_CLOSE_ACKNOWLEDGEMENT_TIMEOUT,
};
pub use desk::{
    attend_operation, consent_for, consent_to_sign, consent_to_sign_and_save,
    consent_to_sign_with_chosen_document, consent_to_the_batch, consent_to_the_confirmed_signature,
    consent_to_the_local_batch, ErrandDesk, Neighbours,
};
pub use download::{download_all, download_one, DownloadError};
pub use invoice_view::{prepare_the_invoice_view, the_invoice_view};
pub use open_with::{copy_to_open, CopyToOpenError};
pub use outcome::{
    BatchConsent, ConfirmationConsent, ErrandStep, ForTheSiteServer, LoadCompletion,
    LoadingConsent, LocalBatchConsent, LocalBatchItem, Moment, NoCertificate, NoChannel,
    PendingSignature, ProtocolCodec, ReceivedDocument, SavingConsent, SigningConsent, SiteOutcome,
};
pub use readers::{after_the_readers, AfterTheReaders};
pub use replies::{
    batch_handed_over, declined, identify_with, identity_handed_over, loaded, saved,
    signature_handed_over, the_signature_did_not_come_out,
};
pub use request::{LocalBatchAsk, SiteRequest};
pub use server_signature::finish_the_server_signature;
pub use state::{Errand, LiveErrand, NegotiatedCodec};

/// Atiende la operación recibida por el canal local.
pub fn attend<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    url: AfirmaUrl,
    reply: ReplyHandle,
    live: &LiveErrand,
) -> Option<ErrandStep> {
    live.an_operation_arrives();
    live.answer_through(reply);
    let step = dispatch(desk, url, live);
    match step {
        Some(ErrandStep::Answering(_)) => live.put_away_the_window(),
        Some(_) => live.reveal_an_immediate_arrival(),
        None => {}
    }
    step
}

/// Reevalúa la petición recibida tras un cambio en los certificados disponibles.
pub fn look_again<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    live: &LiveErrand,
) -> Option<ErrandStep> {
    let url = live.the_request()?;
    dispatch(desk, url, live)
}

fn dispatch<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    url: AfirmaUrl,
    live: &LiveErrand,
) -> Option<ErrandStep> {
    let codec = live.codec()?;
    let step = desk::attend_operation(desk, &url, codec.decode(&url), live);
    Some(remembered(live, step))
}

/// Registra en la memoria del trámite lo que el paso deja pendiente, y publica su momento.
fn remembered(live: &LiveErrand, step: ErrandStep) -> ErrandStep {
    match &step {
        ErrandStep::AskingForConsent { filter, sticky, .. } => {
            live.remember_identity(filter.clone(), *sticky)
        }
        ErrandStep::AskingToSign(asked) => live.remember_signature(state::PendingSignature {
            document: asked.document.handle.clone(),
            sha1_of_the_data: asked.sha1_of_the_data.clone(),
            filter: asked.filter.clone(),
            format: asked.format,
            algorithm: asked.algorithm,
            operation: asked.round.into(),
            from_the_site: asked.from_the_site.clone(),
            unregistered_signatures: asked.unregistered_signatures,
            headless: asked.headless,
            sticky: asked.sticky,
            saving: asked.saving.clone(),
            through_the_server: asked.for_the_site_server.clone().map(|server| {
                state::ServerSignature {
                    format: server.format,
                    document: server.document,
                    round: asked.round,
                    chosen: None,
                    signed: None,
                }
            }),
            area: state::AreaToMark::asked_in(asked),
        }),
        ErrandStep::AskingToConfirm(consent) => live.remember_the_confirmation((**consent).clone()),
        ErrandStep::AskingToSignTheBatch(consent) => live.remember_the_batch(state::PendingBatch {
            request: consent.request.clone(),
            chosen: None,
        }),
        ErrandStep::AskingToSignTheLocalBatch(consent) => {
            live.remember_the_local_batch(state::PendingLocalBatch {
                request: consent.request.clone(),
                batch: consent.batch.clone(),
                documents: consent
                    .items
                    .iter()
                    .map(|item| item.document.handle.clone())
                    .collect(),
                chosen: None,
            })
        }
        ErrandStep::Saving(consent) => live.remember_saving((**consent).clone()),
        ErrandStep::Loading(consent) => live.remember_loading((**consent).clone()),
        ErrandStep::NoCertificate { .. } => live.forget_the_consent(),
        ErrandStep::ShowingTheRefusal(refusal) => live.remember_the_refusal(refusal.clone()),
        ErrandStep::Answering(_) => {}
    }

    if let Some(moment) = step.moment() {
        live.note(moment);
    }
    step
}

/// Resultado del consentimiento de la persona usuaria.
#[derive(Debug)]
pub enum Consented {
    /// Identificación entregada a la sede.
    IdentityHandedOver,
    /// Firma iniciada requiriendo secreto al almacén.
    SigningWith(StoreSecret),
}

/// Por qué la ventana no obtiene lo que pidió del trámite.
#[derive(Debug)]
pub enum ConsentError {
    /// No hay ninguna identificación ni firma pendiente que contestar.
    NothingPending,
    /// El trámite se ha rechazado, y la sede ya lo sabe.
    Refused(SiteRefusal),
    /// La persona no dio lo que se le pidió, y la sede ya ha recibido la cancelación.
    Declined,
}

/// Registra el consentimiento con el certificado seleccionado y avanza el trámite.
pub fn consent<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    certificate: &str,
    live: &LiveErrand,
) -> Result<Consented, ConsentError> {
    if let Some((filter, sticky)) = live.what_the_site_asked() {
        let outcome = identify_with(
            desk.engine,
            desk.neighbours,
            &filter,
            sticky,
            certificate,
            live,
        );
        return match outcome {
            SiteOutcome::Refused(refusal) => Err(ConsentError::Refused(refusal)),
            _ => Ok(Consented::IdentityHandedOver),
        };
    }

    if let Some(pending) = live.the_batch_pending() {
        return the_batch_consented(desk, &pending.request, certificate, live);
    }

    if let Some(pending) = live.the_local_batch_pending() {
        return the_local_batch_consented(desk, pending, certificate, live);
    }

    let Some(pending) = live.the_signature_consented() else {
        return Err(ConsentError::NothingPending);
    };
    if let Err(refusal) = refuse_sha1_unless_allowed(
        pending.asks_for_sha1(),
        desk.neighbours.sha1_allowed() || live.sha1_allowed_once(),
    ) {
        return Err(refused_by_the_protocol(live, refusal));
    }
    if let Some(server) = pending.through_the_server.clone() {
        return server_signature::consented(desk, pending, server, certificate, live);
    }

    match pdf_password::begun_with_the_pdf_password(desk, &pending, certificate) {
        Ok(secret) => {
            stuck_if_the_site_asked(desk, &pending, certificate, live);
            Ok(Consented::SigningWith(secret))
        }
        Err(Unopened::Refused(refusal)) => {
            Err(ConsentError::Refused(told_to_the_site(live, refusal)))
        }
        Err(Unopened::Declined) => {
            declined(live);
            Err(ConsentError::Declined)
        }
    }
}

/// Fija en la sesión el certificado de una firma con `sticky`, como `selectcert`.
fn stuck_if_the_site_asked<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    pending: &state::PendingSignature,
    certificate: &str,
    live: &LiveErrand,
) {
    if !pending.sticky {
        return;
    }
    let Ok(found) = desk.neighbours.listed() else {
        return;
    };
    if let Ok(chosen) = crate::site::application::filtering::usable_certificate_for_the_site(
        desk.engine,
        &pending.filter,
        &found,
        certificate,
        desk.neighbours,
    ) {
        live.stick(chosen.reference());
    }
}

/// El certificado que la persona eligió y el secreto de su almacén, abierto una sola vez.
fn the_chosen_and_its_secret<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    filter: &SiteFilter,
    sticky: bool,
    certificate: &str,
    live: &LiveErrand,
    secret_refused: fn(SigningRefusal) -> SiteRefusal,
) -> Result<(TokenCertificate, StoreSecret), ConsentError> {
    let refused =
        |live: &LiveErrand, refusal| ConsentError::Refused(told_to_the_site(live, refusal));

    let found = desk
        .neighbours
        .listed()
        .map_err(|error| refused(live, SiteRefusal::Token(error)))?;
    let chosen = crate::site::application::filtering::usable_certificate_for_the_site(
        desk.engine,
        filter,
        &found,
        certificate,
        desk.neighbours,
    )
    .map_err(|error| refused(live, SiteRefusal::NotUsableForTheSite(error)))?;

    let secret = desk
        .neighbours
        .secret_of(chosen)
        .map_err(|refusal| refused(live, secret_refused(refusal)))?;

    if sticky {
        live.stick(chosen.reference());
    }

    Ok((chosen.clone(), secret))
}

/// Abre el secreto una sola vez para todas las firmas del lote remoto y apunta el consentido.
fn the_batch_consented<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    request: &crate::site::domain::protocol::BatchRequest,
    certificate: &str,
    live: &LiveErrand,
) -> Result<Consented, ConsentError> {
    let (chosen, secret) = the_chosen_and_its_secret(
        desk,
        request.filter(),
        request.sticky().is_sticky(),
        certificate,
        live,
        SiteRefusal::BatchSigningFailed,
    )?;

    live.remember_the_batch(state::PendingBatch {
        request: request.clone(),
        chosen: Some(chosen),
    });
    Ok(Consented::SigningWith(secret))
}

/// Abre el secreto una sola vez para todas las firmas del lote local y apunta el consentido.
fn the_local_batch_consented<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    pending: state::PendingLocalBatch,
    certificate: &str,
    live: &LiveErrand,
) -> Result<Consented, ConsentError> {
    let (chosen, secret) = the_chosen_and_its_secret(
        desk,
        pending.request.filter(),
        pending.request.sticky().is_sticky(),
        certificate,
        live,
        SiteRefusal::BatchSigningFailed,
    )?;

    live.remember_the_local_batch(state::PendingLocalBatch {
        chosen: Some(chosen),
        ..pending
    });
    Ok(Consented::SigningWith(secret))
}

/// Completa el lote remoto con el secreto ya tecleado: prefirma, `PK1` y postfirma.
pub fn finish_the_batch<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    secret: &ProtectedSecret,
    live: &LiveErrand,
) -> Result<(), ConsentError> {
    let pending = live
        .the_batch_pending()
        .ok_or(ConsentError::NothingPending)?;
    let chosen = pending.chosen.ok_or(ConsentError::NothingPending)?;
    let request = pending.request;

    let result = batch::signed_batch(
        &batch::BatchRun {
            services: desk.batch.as_ref(),
            token: desk.neighbours,
            certificate: &chosen,
            secret,
            sha1_allowed: desk.neighbours.sha1_allowed() || live.sha1_allowed_once(),
        },
        &request,
    )
    .map_err(|refusal| ConsentError::Refused(told_to_the_site(live, refusal)))?;

    let signer_der = request.needcert().then(|| chosen.der().to_vec());
    batch_handed_over(live, result, signer_der);
    Ok(())
}

/// Cierra el lote local con el secreto que se tecleó una sola vez: firma cada elemento por el
/// ciclo de sede, aplicando `stoponerror`.
pub fn finish_the_local_batch<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    secret: &ProtectedSecret,
    live: &LiveErrand,
) -> Result<(), ConsentError> {
    let pending = live
        .the_local_batch_pending()
        .ok_or(ConsentError::NothingPending)?;
    let chosen = pending.chosen.clone().ok_or(ConsentError::NothingPending)?;

    let results = pending
        .batch
        .as_ref()
        .map_err(|unread| SiteRefusal::LocalBatch(unread.to_string()))
        .and_then(|batch| {
            local_batch::signed_local_batch(
                desk,
                &chosen,
                secret,
                batch,
                &pending.documents,
                desk.neighbours.sha1_allowed() || live.sha1_allowed_once(),
            )
        })
        .map_err(|refusal| ConsentError::Refused(told_to_the_site(live, refusal)))?;

    let signer_der = pending.request.needcert().then(|| chosen.der().to_vec());
    batch_handed_over(live, build_local_result(&results), signer_der);
    Ok(())
}

/// Completa la fase final de la firma para la sede y entrega el resultado, o el paso de
/// guardado si la firma venía de `signandsave`.
pub fn finish<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    live: &LiveErrand,
) -> Result<Option<ErrandStep>, SiteRefusal> {
    let saving = live
        .the_signature_consented()
        .and_then(|pending| pending.saving);
    let signed = match server_signature::the_signature_from_the_server(live) {
        Some(signed) => signed,
        None => signing::finish_for_the_site(desk.neighbours)
            .map_err(|refusal| told_to_the_site(live, refusal))?,
    };

    Ok(match saving {
        None => {
            signature_handed_over(live, &signed);
            None
        }
        Some(hints) => Some(remembered(
            live,
            ErrandStep::Saving(Box::new((*hints).into_consent(&signed))),
        )),
    })
}

/// Completa el selector abierto por la orden de Tauri con lo que la persona eligió: si el
/// selector esperaba un documento para `signandsave`, lo lee y continúa el trámite; si era un
/// `load` corriente, entrega lo elegido a la sede.
pub fn document_chosen<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    chosen: &[(String, PathBuf)],
    live: &LiveErrand,
) -> LoadCompletion {
    let to_sign = live
        .the_loading_pending()
        .and_then(|pending| pending.to_sign);
    let Some(request) = to_sign else {
        return LoadCompletion::Delivered(loaded(desk.scratch.as_ref(), chosen, live));
    };

    let Some((name, path)) = chosen.first() else {
        return LoadCompletion::Delivered(replies::declined(live));
    };
    let chosen_name = Some(name.clone());
    live.name_the_chosen_document(name.clone());
    let document = match desk.scratch.read(path) {
        Ok(document) => document,
        Err(detail) => {
            return LoadCompletion::Delivered(replies::over(
                live,
                SiteOutcome::Refused(SiteRefusal::CannotReadData(detail)),
            ))
        }
    };

    let ours = match desk.neighbours.listed() {
        Ok(ours) => ours,
        Err(error) => {
            return LoadCompletion::Delivered(replies::over(
                live,
                SiteOutcome::Refused(SiteRefusal::Token(error)),
            ))
        }
    };

    LoadCompletion::Continues(remembered(
        live,
        desk::consent_to_sign_with_chosen_document(
            desk,
            *request,
            document,
            chosen_name,
            ours,
            live,
        ),
    ))
}

/// Sigue con la firma que la persona acaba de confirmar: fija la clave y repite la validación.
pub fn confirm<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    live: &LiveErrand,
) -> Result<ErrandStep, ConsentError> {
    let Some(pending) = live.the_confirmation_pending() else {
        return Err(ConsentError::NothingPending);
    };

    let ours = desk
        .neighbours
        .listed()
        .map_err(|error| ConsentError::Refused(SiteRefusal::Token(error)))?;

    Ok(remembered(
        live,
        desk::consent_to_the_confirmed_signature(desk, pending, ours, live),
    ))
}

fn told_to_the_site(live: &LiveErrand, refusal: SiteRefusal) -> SiteRefusal {
    match the_signature_did_not_come_out(live, refusal) {
        SiteOutcome::Refused(refusal) => refusal,
        answered => unreachable!("una firma que no sale es siempre un rechazo: {answered:?}"),
    }
}

fn refused_by_the_protocol(live: &LiveErrand, refusal: Refusal) -> ConsentError {
    let detail = refusal.detail().to_owned();
    replies::over(live, SiteOutcome::RefusedByTheProtocol(refusal));
    ConsentError::Refused(SiteRefusal::Sha1NotAllowed(detail))
}

/// Una orden entró en pánico: el trámite que esperaba a la persona se cierra con el código de su fase, o con el rechazo que ya enseñaba.
pub fn broke_down(live: &LiveErrand) -> Option<SiteOutcome> {
    let outcome = match live.the_phase()? {
        Ok(phase) => SiteOutcome::Refused(SiteRefusal::BrokeDown(phase)),
        Err(shown) => SiteOutcome::RefusedByTheProtocol(shown),
    };
    Some(replies::over(live, outcome))
}

/// Cancela el trámite de sede notificando cancelación a la sede.
pub fn decline(live: &LiveErrand) -> SiteOutcome {
    declined(live)
}

/// La persona descarta el aviso del cliente web antiguo, y el arranque que retenía sigue; `true` si lo había.
pub fn dismiss_the_warning(live: &LiveErrand) -> bool {
    let Some(launch) = live.take_the_held_launch() else {
        return false;
    };
    live.note(Moment::Waiting);
    launch();
    true
}
