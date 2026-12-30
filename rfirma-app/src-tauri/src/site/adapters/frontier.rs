//! La única traducción de los rechazos del trámite: a la vista de la ventana y al código `SAF_NN` de la sede (ADR-0009).

use crate::crossing::Failure;
use crate::identity::adapters::failures::code_of_token;
use crate::signing::adapters::failures::{code_of_bridge, code_of_inadmissible};
use crate::site::application::errand::{ConsentError, CopyToOpenError, DownloadError, SiteRefusal};
use crate::site::application::filtering::FilteringError;
use crate::site::application::session::ErrandPhase;
use crate::site::domain::batch_error::{BatchError, Situation as BatchSituation};
use crate::site::domain::channel::Situation as ChannelSituation;
use crate::site::domain::protocol::{SafCode, WireAnswer};
use crate::site::domain::relay_error::Situation as RelaySituation;
use crate::site::domain::triphase_server::Situation as TriphaseSituation;

/// La vista para la ventana y el código para la sede de un rechazo, decididos juntos.
#[expect(clippy::too_many_lines)]
pub fn told(refusal: &SiteRefusal) -> (Failure, SafCode) {
    match refusal {
        SiteRefusal::Token(error) => (
            Failure::from(error.clone()),
            code_of_token(error.situation()),
        ),
        SiteRefusal::Inadmissible(refusal) => {
            (Failure::from(*refusal), code_of_inadmissible(*refusal))
        }
        SiteRefusal::Policies(error) => (Failure::from(error), code_of_bridge(error)),
        SiteRefusal::CouldNotFilter(error) => (Failure::from(error), SafCode::CannotAccessKeystore),
        SiteRefusal::NoCertificateTheSiteAccepts => (
            Failure::new(
                "certificateNotFound",
                "no queda ningun certificado que la sede acepte",
            ),
            SafCode::NoCertificatesInKeystore,
        ),
        SiteRefusal::NotUsableForTheSite(error @ FilteringError::ModuleNotDiscovered(_)) => {
            (Failure::from(error), SafCode::CannotAccessKeystore)
        }
        SiteRefusal::NotUsableForTheSite(error) => {
            (Failure::from(error), SafCode::NoCertificatesInKeystore)
        }
        SiteRefusal::ScratchFolderMissing(detail) => (
            Failure::new("folderMissing", detail.clone()),
            SafCode::CannotSaveData,
        ),
        SiteRefusal::ScratchUnwritable(detail) => (
            Failure::new("unwritable", detail.clone()),
            SafCode::CannotSaveData,
        ),
        SiteRefusal::CannotLoadData(detail) => (
            Failure::new("unreadable", detail.clone()),
            SafCode::CannotLoadData,
        ),
        SiteRefusal::CannotReadData(detail) => (
            Failure::new("documentUnreadable", detail.clone()),
            SafCode::CannotReadData,
        ),
        SiteRefusal::Signing(refusal) => (
            Failure {
                situation: refusal.situation.clone(),
                detail: refusal.detail.clone(),
                attempts_left: refusal.attempts_left,
            },
            refusal.code,
        ),
        SiteRefusal::Batch(error) => (
            Failure::new(label_of_batch(error.situation()), error.detail().to_owned()),
            code_of_batch(error),
        ),
        SiteRefusal::BatchSigningFailed(refusal) => (
            Failure {
                situation: refusal.situation.clone(),
                detail: refusal.detail.clone(),
                attempts_left: refusal.attempts_left,
            },
            SafCode::BatchSignature,
        ),
        SiteRefusal::LocalBatch(detail) => (
            Failure::new("localBatchSign", detail.clone()),
            SafCode::LocalBatchSign,
        ),
        SiteRefusal::InvalidSignature(reason) => (
            Failure::new("invalidSignature", reason.clone()),
            SafCode::InvalidSignature,
        ),
        SiteRefusal::ConfirmationNeeded(message) => {
            about_the_detail("confirmationNeeded", message, SafCode::ConfirmationNeeded)
        }
        SiteRefusal::Sha1NotAllowed(detail) => about_the_detail("sha1", detail, SafCode::Params),
        SiteRefusal::CouldNotValidate(error) => (Failure::from(error), code_of_bridge(error)),
        SiteRefusal::Triphase(error) => (
            Failure::new(
                label_of_triphase(error.situation()),
                error.detail().to_owned(),
            ),
            code_of_triphase(error.situation()),
        ),
        SiteRefusal::BrokeDown(phase) => (
            Failure::new("internalFailure", refusal.description()),
            code_of_a_phase_that_broke_down(*phase),
        ),
    }
}

/// El código que el trámite ya contesta cuando esa fase falla por otra causa: el catálogo no tiene uno genérico.
fn code_of_a_phase_that_broke_down(phase: ErrandPhase) -> SafCode {
    match phase {
        ErrandPhase::Identification => SafCode::CannotAccessKeystore,
        ErrandPhase::Signature => SafCode::SignatureFailed,
        ErrandPhase::Batch => SafCode::BatchSignature,
        ErrandPhase::LocalBatch => SafCode::LocalBatchSign,
        ErrandPhase::Saving => SafCode::CannotSaveData,
        ErrandPhase::Loading => SafCode::CannotLoadData,
    }
}

fn about_the_detail(situation: &str, detail: &str, code: SafCode) -> (Failure, SafCode) {
    (Failure::new(situation, detail), code)
}

/// Etiqueta de ventana de una situación de la firma contra el servidor trifásico.
fn label_of_triphase(situation: TriphaseSituation) -> &'static str {
    match situation {
        TriphaseSituation::ServerUrlMissing => "triphaseServerUrlMissing",
        TriphaseSituation::ServerException => "triphaseServerException",
        TriphaseSituation::ServerUnreachable => "triphaseServerUnreachable",
        TriphaseSituation::UnexpectedAnswer => "triphaseServerUnexpectedAnswer",
        TriphaseSituation::UntrustedServerCertificate => "untrustedServerCertificate",
    }
}

/// Código de protocolo de una situación de la firma contra el servidor trifásico (`ProtocolInvocationLauncherSign`, 1.9.2).
pub fn code_of_triphase(situation: TriphaseSituation) -> SafCode {
    match situation {
        TriphaseSituation::ServerUrlMissing => SafCode::Params,
        TriphaseSituation::ServerException => SafCode::RecoverServerDocument,
        TriphaseSituation::ServerUnreachable
        | TriphaseSituation::UnexpectedAnswer
        | TriphaseSituation::UntrustedServerCertificate => SafCode::SignatureFailed,
    }
}

/// Etiqueta de ventana de una situación del lote remoto, tal y como la ve `told`.
fn label_of_batch(situation: BatchSituation) -> &'static str {
    match situation {
        BatchSituation::PresignerUnreachable => "presignerUnreachable",
        BatchSituation::PostsignerUnreachable => "postsignerUnreachable",
        BatchSituation::InvalidPresignResponse => "invalidPresignResponse",
        BatchSituation::InvalidPostsignResponse => "invalidPostsignResponse",
        BatchSituation::UntrustedServerCertificate => "untrustedServerCertificate",
    }
}

/// Código de protocolo de un fallo del lote remoto (`ProtocolInvocationLauncherBatch`, 1.9.2).
pub fn code_of_batch(error: &BatchError) -> SafCode {
    match (error.situation(), error.http_status()) {
        (_, Some(400)) => SafCode::Params,
        (_, Some(400..=499)) => SafCode::ContactBatchService,
        (
            BatchSituation::PresignerUnreachable
            | BatchSituation::PostsignerUnreachable
            | BatchSituation::UntrustedServerCertificate,
            _,
        ) => SafCode::ContactBatchService,
        (BatchSituation::InvalidPresignResponse | BatchSituation::InvalidPostsignResponse, _) => {
            SafCode::BatchSignature
        }
    }
}

/// Código que recibe la sede por un rechazo del trámite.
pub fn code_of(refusal: &SiteRefusal) -> SafCode {
    told(refusal).1
}

impl From<&SiteRefusal> for Failure {
    fn from(refusal: &SiteRefusal) -> Self {
        told(refusal).0
    }
}

impl From<SiteRefusal> for Failure {
    fn from(refusal: SiteRefusal) -> Self {
        Self::from(&refusal)
    }
}

impl From<ConsentError> for Failure {
    fn from(error: ConsentError) -> Self {
        match error {
            ConsentError::NothingPending => Self::new(
                "siteErrandNotLive",
                "no hay ninguna identificacion ni firma pendiente que contestar",
            ),
            ConsentError::Refused(refusal) | ConsentError::Shown(refusal) => refusal.into(),
            ConsentError::Declined => Self::new(
                "userCancelled",
                "la persona no ha dado la contraseña del PDF",
            ),
        }
    }
}

impl From<CopyToOpenError> for Failure {
    fn from(error: CopyToOpenError) -> Self {
        match error {
            CopyToOpenError::NotReceived(handle) => Self::new(
                "documentUnreadable",
                format!("el consentimiento en curso no enseña el documento {handle}"),
            ),
            CopyToOpenError::Unreadable(detail) => Self::new("documentUnreadable", detail),
            CopyToOpenError::Unrecognised => {
                Self::new("unrecognisedType", "el tipo del documento no se reconoce")
            }
            CopyToOpenError::Unwritable(detail) => Self::new("unknown", detail),
        }
    }
}

impl From<DownloadError> for Failure {
    fn from(error: DownloadError) -> Self {
        match error {
            DownloadError::NotReceived(handle) => Self::new(
                "documentUnreadable",
                format!("el consentimiento en curso no enseña el documento {handle}"),
            ),
            DownloadError::NothingReceived => Self::new(
                "siteErrandNotLive",
                "el consentimiento en curso no enseña ningún documento",
            ),
            DownloadError::Unreadable(detail) | DownloadError::NoDialog(detail) => {
                Self::new("documentUnreadable", detail)
            }
            DownloadError::Unpackable(detail) | DownloadError::Unwritable(detail) => {
                Self::new("saveDestinationUnwritable", detail)
            }
        }
    }
}

/// Código de protocolo de una situación del canal local.
pub fn code_of_channel(situation: ChannelSituation) -> SafCode {
    match situation {
        ChannelSituation::NoDrawnPortIsFree
        | ChannelSituation::ServedByAnotherInstance
        | ChannelSituation::NotListening => SafCode::CannotOpenSocket,
        ChannelSituation::MaterialNotUsable => SafCode::CannotAccessSslKeystore,
        // El servidor intermedio siempre trae su propio rechazo ya clasificado (ver `code_of_relay`).
        ChannelSituation::Relay => SafCode::CannotOpenSocket,
    }
}

/// Código de protocolo de una situación del servidor intermedio, calcados del original.
pub fn code_of_relay(situation: RelaySituation) -> SafCode {
    match situation {
        RelaySituation::ServletUnreachable | RelaySituation::UntrustedServerCertificate => {
            SafCode::RecoveringData
        }
        RelaySituation::DecryptionFailed => SafCode::DecryptingData,
        RelaySituation::UploadRejected => SafCode::SendingResult,
    }
}

/// Construye la respuesta de cancelación voluntaria por parte del usuario.
pub fn cancelled() -> WireAnswer {
    WireAnswer::Cancelled
}

impl From<&FilteringError> for Failure {
    fn from(error: &FilteringError) -> Self {
        match error {
            FilteringError::Token(error) => error.clone().into(),
            FilteringError::Engine(error) => error.into(),
            FilteringError::EngineOutOfRange(index) => Self::new(
                "bridgeFailed",
                format!("el motor de filtros ha devuelto el indice {index}"),
            ),
            FilteringError::ExcludedByTheSite(label) => Self::new(
                "certificateNotFound",
                format!("la sede excluye {label}: su filtro ya no lo acepta"),
            ),
            FilteringError::ModuleNotDiscovered(library) => Self::new(
                "unsupportedKeyStore",
                format!("rFirma no carga la biblioteca '{library}' que nombra la sede"),
            ),
        }
    }
}

impl From<FilteringError> for Failure {
    fn from(error: FilteringError) -> Self {
        Self::from(&error)
    }
}

#[cfg(test)]
mod tests;
