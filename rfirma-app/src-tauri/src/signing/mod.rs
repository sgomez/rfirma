//! Contexto `signing` (ADR-0017): la raíz de composición, `SigningRoot`, y lo que presta a los vecinos.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::crossing::Failure;
use crate::documents::domain::document::Document;
use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::identity::ports::{OriginWindow, SecretPrompter};
use adapters::files::DocumentInMemory;
use adapters::isolate::Isolate;
use adapters::memory::Memory;
use application::configuration_memory::Configuration;
use application::session::{CycleFailure, DocumentToSign, Signed, SigningSession};

pub use application::session::DeclaredByTheSite;
use base64::Engine;
use domain::{DocumentSignatures, SigningChoice, VersionExtension};
use ports::Signer;

/// La raíz de `signing`: la memoria entre sesiones, el hilo del aislado y la sesión de firma.
pub struct SigningRoot {
    /// Las dos memorias y la configuración viva (ADR-0010).
    pub memory: Arc<Memory>,
    /// El hilo dueño del isolate.
    pub isolate: Isolate,
    /// La sesión de firma a medias.
    pub session: SigningSession,
    /// De dónde salen los bytes del documento que se firma.
    pub files: Arc<dyn ports::DocumentBytes + Send + Sync>,
    /// El prompter que solicita el secreto interactivo (PIN), puerto de `identity`.
    pub prompter: Arc<dyn SecretPrompter + Send + Sync>,
    /// Si se ha pedido detener la Firma en lote en marcha.
    pub stop_the_mass_signing: AtomicBool,
}

/// La sesión de firma del proceso; con rades, sella con la TSA que pida la sede (ADR-0030).
pub fn session_of_this_process() -> SigningSession {
    #[cfg(feature = "rades")]
    return SigningSession::stamping_with(Arc::new(adapters::tsa::HttpTimestampAuthority));
    #[cfg(not(feature = "rades"))]
    SigningSession::default()
}

impl SigningRoot {
    /// Una instantánea de la configuración viva.
    pub fn configuration(&self) -> Configuration {
        self.memory.configuration()
    }

    /// Si hay una firma a medias.
    pub fn is_live(&self) -> bool {
        application::session::is_live(&self.session)
    }

    /// Ruta del último documento firmado entregado en esta sesión (ADR-0011).
    pub fn signed_document(&self) -> Result<PathBuf, CycleFailure> {
        application::session::signed_document(&self.session)
    }

    /// Directorio del último documento firmado entregado en esta sesión (ADR-0011).
    pub fn signed_folder(&self) -> Result<PathBuf, CycleFailure> {
        application::session::signed_folder(&self.session)
    }

    /// Prefirma de un trámite de sede sobre el documento de paso y el certificado ya cribado.
    pub fn begin_for_the_site(
        &self,
        handle: &str,
        document: Document,
        chosen: &TokenCertificate,
        declared: DeclaredByTheSite<'_>,
        signer: &dyn Signer,
    ) -> Result<StoreSecret, CycleFailure> {
        application::session::begin_for_the_site(
            self.files.as_ref(),
            DocumentToSign {
                handle: handle.to_owned(),
                document,
            },
            chosen,
            declared,
            signer,
            &self.isolate,
            &self.session,
        )
    }

    /// La firma local de unos bytes como revisión incremental, que empieza por todos ellos; pide el PIN si hace falta y no toca la firma a medias.
    pub fn signed_as_incremental_revision(
        &self,
        pdf: &[u8],
        chosen: &TokenCertificate,
        choice: &SigningChoice,
        signer: &dyn Signer,
    ) -> Result<Vec<u8>, Failure> {
        let session = SigningSession::default();
        application::session::begin_as_incremental_revision(
            &DocumentInMemory(pdf),
            DocumentToSign {
                handle: String::new(),
                document: Document::passing_through(PathBuf::new()),
            },
            chosen,
            choice,
            signer,
            &self.isolate,
            &session,
        )?;
        adapters::prompted_secret::sign_on_token_with_prompter(
            signer,
            &session,
            self.prompter.as_ref(),
            self.configuration().language,
            OriginWindow::Main,
        )?;
        let signed = application::session::finish(&self.isolate, &session)?;
        Ok(signed.completed.into_signed_document())
    }

    /// La previsualización de esos bytes con su firma visible, sin firmar ni pedir el PIN.
    pub fn previewed(
        &self,
        pdf: &[u8],
        chosen: &TokenCertificate,
        choice: &SigningChoice,
    ) -> Result<Vec<u8>, CycleFailure> {
        application::preview::compose(
            &DocumentInMemory(pdf),
            &Document::passing_through(PathBuf::new()),
            chosen,
            choice,
            &self.isolate,
        )
    }

    /// Fase de firma en el token con el secreto ya conocido (ADR-0001).
    pub fn sign_on_token(
        &self,
        signer: &dyn Signer,
        secret: &ProtectedSecret,
    ) -> Result<(), CycleFailure> {
        application::session::sign_on_token(signer, &self.session, secret)
    }

    /// Postfirma: el ciclo completado, sin entregar nada.
    pub fn finish(&self) -> Result<Signed, CycleFailure> {
        application::session::finish(&self.isolate, &self.session)
    }
}

/// Las firmas que trae un documento, leídas con el motor que se da.
pub fn read_signatures(
    document: &[u8],
    engine: &dyn ports::PreviousSignaturesEngine,
) -> Result<DocumentSignatures, application::cycle::CycleError> {
    application::reading::signatures_of(document, engine)
}

/// Si `next` extiende a `previous` con exactamente una firma y sin alterar lo que se ve.
pub fn version_extension(
    previous: &[u8],
    next: &[u8],
    engine: &dyn ports::VersionExtensionEngine,
) -> Result<VersionExtension, application::cycle::CycleError> {
    let encoded = |pdf: &[u8]| base64::engine::general_purpose::STANDARD.encode(pdf);
    Ok(engine.version_extension(&encoded(previous), &encoded(next))?)
}
