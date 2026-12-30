//! `Neighbourhood`, el único implementador de producción del puerto `Neighbours`, lo que el trámite pide a los vecinos, servido por sus tres raíces: certificados, documento de paso y firma.

use std::path::PathBuf;

use crate::crossing::Failure;
use crate::documents::adapters::failures::code_of_document;
use crate::documents::DocumentsRoot;
use crate::identity::adapters::failures::code_of_token;
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::{ListedCertificate, TokenCertificate};
use crate::identity::domain::error::{Situation, TokenError};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::{PinWarning, SecretName, StoreSecret};
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::identity::ports::{OriginWindow, SecretPromptRequest};
use crate::identity::IdentityRoot;
use crate::signing::adapters::failures::told_of_cycle;
use crate::signing::ports::Signer;
use crate::signing::{DeclaredByTheSite, SigningRoot};
use crate::site::domain::protocol::{AlgorithmReading, AskedAlgorithm};
use crate::site::domain::signing::{SigningRefusal, SiteSignature};
use crate::site::ports::{digest_of, signing_refusal_of, Neighbours, SiteSigningRequest};

/// Las tres raíces vecinas, vistas por el trámite a través de su único puerto.
#[derive(Clone, Copy)]
pub struct Neighbourhood<'a> {
    /// Quien tiene los certificados.
    pub identity: &'a IdentityRoot,
    /// Quien apunta los documentos.
    pub documents: &'a DocumentsRoot,
    /// Quien firma.
    pub signing: &'a SigningRoot,
}

impl Neighbours for Neighbourhood<'_> {
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError> {
        self.identity.certificates()
    }

    fn rows_of(&self, found: Vec<TokenCertificate>) -> Vec<ListedCertificate> {
        self.identity.rows_of(found)
    }

    fn discovered_module(&self, library: &str) -> Option<PathBuf> {
        self.identity.discovered_module(library)
    }

    fn usable<'a>(
        &self,
        found: &'a [TokenCertificate],
        handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError> {
        self.identity.usable(found, handle)
    }

    fn automatic_selection_honoured(&self) -> bool {
        self.signing.configuration().honour_automatic_selection
    }

    fn site_default(&self) -> Option<SiteDefaultCertificate> {
        self.identity.memory.site_default_certificate()
    }

    fn save_site_default(&self, chosen: Option<&TokenCertificate>) {
        let _ = match chosen {
            Some(certificate) => self.identity.memory.remember_the_site_default(certificate),
            None => self.identity.memory.forget_the_site_default(),
        };
    }

    fn sha1_allowed(&self) -> bool {
        self.signing.configuration().allow_sha1
    }

    fn open_unrecorded(&self, path: PathBuf) -> String {
        self.documents.open_unrecorded(path)
    }

    fn begin(&self, request: SiteSigningRequest<'_>) -> Result<StoreSecret, SigningRefusal> {
        let document = self
            .documents
            .opened_document(request.document)
            .map_err(|error| {
                signing_refusal_of((Failure::from(error.clone()), code_of_document(&error)))
            })?;
        let algorithm = SignatureAlgorithm::composed(
            digest_of(request.algorithm),
            request.certificate.key_kind(),
        )
        .map_err(refusal_of_token)?;
        self.signing
            .begin_for_the_site(
                request.document,
                document,
                request.certificate,
                DeclaredByTheSite {
                    format: request.format,
                    algorithm,
                    operation: request.operation,
                    parameters: request.from_the_site,
                    allow_unregistered_signatures: request.allow_unregistered_signatures,
                },
                &self.identity.signer(),
            )
            .map_err(|failure| signing_refusal_of(told_of_cycle(&failure)))
    }

    fn sign_on_token(&self, secret: &ProtectedSecret) -> Result<(), SigningRefusal> {
        self.signing
            .sign_on_token(&self.identity.signer(), secret)
            .map_err(|failure| signing_refusal_of(told_of_cycle(&failure)))
    }

    fn finish(&self) -> Result<SiteSignature, SigningRefusal> {
        let signed = self
            .signing
            .finish()
            .map_err(|failure| signing_refusal_of(told_of_cycle(&failure)))?;
        Ok(SiteSignature {
            signature: signed.completed.into_signed_document(),
            signer_der: signed.signer_der,
        })
    }

    fn the_pdf_password(&self, after_a_wrong_one: bool) -> Option<String> {
        let typed = self
            .signing
            .prompter
            .prompt_secret(&SecretPromptRequest {
                secret: SecretName::DocumentPassword,
                holder: None,
                language: self.signing.configuration().language,
                incorrect_secret: after_a_wrong_one,
                pin_warning: PinWarning::Quiet,
                origin_window: Some(OriginWindow::Site),
            })
            .ok()?;
        typed.as_str().ok().map(str::to_owned)
    }

    fn secret_of(&self, certificate: &TokenCertificate) -> Result<StoreSecret, SigningRefusal> {
        secret_for_the_remote_batch(&self.identity.signer(), certificate)
    }

    fn sign(
        &self,
        certificate: &TokenCertificate,
        secret: &ProtectedSecret,
        algorithm: &str,
        data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal> {
        signed_for_the_remote_batch(
            &self.identity.signer(),
            certificate,
            secret,
            algorithm,
            data,
        )
    }
}

/// El secreto del certificado, pedido una sola vez para todas las firmas del lote remoto.
pub fn secret_for_the_remote_batch(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
) -> Result<StoreSecret, SigningRefusal> {
    signer
        .secret_of(certificate.reference())
        .map_err(refusal_of_token)
}

/// Los bytes del lote remoto firmados por el token, sin ciclo, con el algoritmo que declaró la sede.
pub fn signed_for_the_remote_batch(
    signer: &dyn Signer,
    certificate: &TokenCertificate,
    secret: &ProtectedSecret,
    algorithm: &str,
    data: &[u8],
) -> Result<Vec<u8>, SigningRefusal> {
    let asked = digest_named(algorithm)
        .ok_or_else(|| no_mechanism_for(algorithm))
        .and_then(|asked| SignatureAlgorithm::composed(digest_of(asked), certificate.key_kind()))
        .map_err(refusal_of_token)?;
    signer
        .sign_with_secret(certificate.reference(), secret, asked, data)
        .map_err(refusal_of_token)
}

/// La huella que nombra la cabecera, SHA-1 incluida: el trámite ya la admitió con la preferencia.
fn digest_named(algorithm: &str) -> Option<AskedAlgorithm> {
    match AskedAlgorithm::read(algorithm) {
        AlgorithmReading::Attended(asked) => Some(asked),
        AlgorithmReading::Sha1 => Some(AskedAlgorithm::Sha1),
        AlgorithmReading::Unrecognized => None,
    }
}

fn no_mechanism_for(algorithm: &str) -> TokenError {
    TokenError::new(
        Situation::MechanismNotOffered,
        format!("el token no firma con '{algorithm}': no esta en el catalogo del original"),
    )
}

fn refusal_of_token(error: TokenError) -> SigningRefusal {
    let code = code_of_token(error.situation());
    signing_refusal_of((Failure::from(error), code))
}

#[cfg(test)]
mod tests;
