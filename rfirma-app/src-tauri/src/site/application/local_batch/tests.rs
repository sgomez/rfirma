//! Pruebas de las guardas del bucle que no llegan a tocar el ciclo de firma.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::*;
use crate::identity::application::tests::a_usable_certificate;
use crate::identity::domain::certificate::{ListedCertificate, TokenCertificate};
use crate::identity::domain::error::TokenError;
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::signing::domain::bridge::BridgeError;
use crate::site::domain::batch::parse_local_batch;
use crate::site::domain::signing::{SigningRefusal, SiteSignature};
use crate::site::ports::{BatchServices, Neighbours, Scratch};

/// Vecinos, motor y polìtica que revientan si el bucle llega a usarlos: las dos guardas de
/// arriba deben devolver antes de tocar nada de esto.
struct Untouched;

impl Neighbours for Untouched {
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError> {
        unreachable!("la guarda no llega a listar certificados")
    }

    fn rows_of(&self, _found: Vec<TokenCertificate>) -> Vec<ListedCertificate> {
        unreachable!("la guarda no llega a formar filas")
    }

    fn discovered_module(&self, _library: &str) -> Option<PathBuf> {
        unreachable!("la guarda no llega a acotar el listado")
    }

    fn usable<'a>(
        &self,
        _found: &'a [TokenCertificate],
        _handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError> {
        unreachable!("la guarda no llega a buscar el certificado")
    }

    fn automatic_selection_honoured(&self) -> bool {
        unreachable!("la guarda no llega a elegir certificado")
    }

    fn site_default(&self) -> Option<SiteDefaultCertificate> {
        unreachable!("la guarda no llega a elegir certificado")
    }

    fn save_site_default(&self, _chosen: Option<&TokenCertificate>) {
        unreachable!("la guarda no llega a elegir certificado")
    }

    fn sha1_allowed(&self) -> bool {
        false
    }

    fn open_unrecorded(&self, _path: PathBuf) -> String {
        unreachable!("la guarda no llega a abrir ningún documento")
    }

    fn begin(
        &self,
        _request: crate::site::ports::SiteSigningRequest<'_>,
    ) -> Result<crate::identity::domain::secret::StoreSecret, SigningRefusal> {
        unreachable!("la guarda no llega a abrir el ciclo")
    }

    fn sign_on_token(
        &self,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), SigningRefusal> {
        unreachable!("la guarda no llega a firmar")
    }

    fn finish(&self) -> Result<SiteSignature, SigningRefusal> {
        unreachable!("la guarda no llega a cerrar el ciclo")
    }

    fn the_pdf_password(&self, _after_a_wrong_one: bool) -> Option<String> {
        unreachable!("la guarda no llega a pedir la contraseña del PDF")
    }

    fn secret_of(
        &self,
        _certificate: &TokenCertificate,
    ) -> Result<crate::identity::domain::secret::StoreSecret, SigningRefusal> {
        unreachable!("la guarda no llega a pedir el secreto")
    }

    fn sign(
        &self,
        _certificate: &TokenCertificate,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        _algorithm: &str,
        _data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal> {
        unreachable!("la guarda no llega a firmar bytes")
    }
}

impl FilterEngine for Untouched {
    fn select(&self, _properties: &str, _certificates: &str) -> Result<Vec<usize>, BridgeError> {
        unreachable!("la guarda no llega a filtrar")
    }
}

impl PolicyEngine for Untouched {
    fn expand(
        &self,
        _extra_params: &str,
        _format: &str,
        _signed_data_length: usize,
    ) -> Result<String, BridgeError> {
        unreachable!("la guarda no llega a expandir políticas")
    }
}

impl Scratch for Untouched {
    fn make_the_folder(&self, _folder: &Path) -> Result<(), String> {
        unreachable!("la guarda no llega a tocar disco")
    }

    fn write(&self, _path: &Path, _bytes: &[u8]) -> Result<(), String> {
        unreachable!("la guarda no llega a escribir nada")
    }

    fn read(&self, _path: &Path) -> Result<Vec<u8>, String> {
        unreachable!("la guarda no llega a leer nada")
    }

    fn erase(&self, _path: &Path) {
        unreachable!("la guarda no llega a borrar nada")
    }
}

impl BatchServices for Untouched {
    fn presign(
        &self,
        _service_url: &str,
        _format: crate::site::domain::batch::BatchFormat,
        _lote: &str,
        _certs: &[Vec<u8>],
    ) -> Result<Vec<u8>, crate::site::domain::batch_error::BatchError> {
        unreachable!("la guarda no llega a hablar con los servlets")
    }

    fn postsign(
        &self,
        _service_url: &str,
        _format: crate::site::domain::batch::BatchFormat,
        _lote: &str,
        _certs: &[Vec<u8>],
        _triphase: &crate::site::domain::batch::TriphaseData,
    ) -> Result<Vec<u8>, crate::site::domain::batch_error::BatchError> {
        unreachable!("la guarda no llega a hablar con los servlets")
    }
}

fn a_desk_that_is_never_touched(home: &Path) -> ErrandDesk<'static, Untouched, Untouched> {
    ErrandDesk {
        engine: Box::leak(Box::new(Untouched)),
        policies: Box::leak(Box::new(Untouched)),
        validation: &crate::site::application::tests::NotAsked,
        neighbours: &Untouched,
        scratch_dir: home.join("errand"),
        scratch: Arc::new(Untouched),
        batch: Arc::new(Untouched),
        triphase: Arc::new(crate::site::application::tests::InMemoryTriphaseServer::default()),
    }
}

fn a_local_batch(json: &str) -> LocalBatch {
    parse_local_batch(json.as_bytes()).expect("el lote de la prueba deberia ser valido")
}

#[test]
fn an_empty_batch_cannot_even_start() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let desk = a_desk_that_is_never_touched(home.path());
    let certificate = a_usable_certificate("FIRMA");
    let batch = a_local_batch(
        r#"{"algorithm":"SHA256","format":"auto","stoponerror":false,"singlesigns":[]}"#,
    );

    let refusal = signed_local_batch(
        &desk,
        &certificate,
        &crate::identity::domain::protected_secret::ProtectedSecret::from_str("1234"),
        &batch,
        &[],
        false,
    )
    .expect_err("un lote sin firmas no puede empezar");

    assert!(matches!(refusal, SiteRefusal::LocalBatch(_)));
}

#[test]
fn a_batch_with_an_algorithm_rfirma_does_not_sign_is_refused() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let desk = a_desk_that_is_never_touched(home.path());
    let certificate = a_usable_certificate("FIRMA");
    let batch = a_local_batch(
        r#"{"algorithm":"RIPEMD160","format":"auto","stoponerror":false,"singlesigns":[{"id":"1","datareference":"ZGF0bw=="}]}"#,
    );

    let refusal = signed_local_batch(
        &desk,
        &certificate,
        &crate::identity::domain::protected_secret::ProtectedSecret::from_str("1234"),
        &batch,
        &["doc-1".to_owned()],
        false,
    )
    .expect_err("RIPEMD160 no se atiende");

    assert!(matches!(refusal, SiteRefusal::LocalBatch(_)));
}

#[test]
fn without_the_preference_a_batch_with_sha1_is_refused_as_sha1_before_signing_any_item() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let desk = a_desk_that_is_never_touched(home.path());
    let certificate = a_usable_certificate("FIRMA");
    let batch = a_local_batch(
        r#"{"algorithm":"SHA1withRSA","format":"auto","stoponerror":false,"singlesigns":[{"id":"1","datareference":"ZGF0bw=="}]}"#,
    );

    let refusal = signed_local_batch(
        &desk,
        &certificate,
        &crate::identity::domain::protected_secret::ProtectedSecret::from_str("1234"),
        &batch,
        &["doc-1".to_owned()],
        false,
    )
    .expect_err("SHA-1 no se atiende");

    let SiteRefusal::Signing(refused) = refusal else {
        panic!("es la situacion SHA-1: {refusal:?}");
    };
    assert_eq!(refused.situation, "sha1");
    assert_eq!(
        refused.code,
        crate::site::domain::protocol::SafCode::LocalBatchSign
    );
}

#[test]
fn a_pades_countersign_in_the_batch_fails_that_item_without_signing_it() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let desk = a_desk_that_is_never_touched(home.path());
    let certificate = a_usable_certificate("FIRMA");
    let batch = a_local_batch(
        r#"{"algorithm":"SHA256","format":"PAdES","suboperation":"countersign","stoponerror":false,"singlesigns":[{"id":"1","datareference":"ZGF0bw=="}]}"#,
    );

    let results = signed_local_batch(
        &desk,
        &certificate,
        &crate::identity::domain::protected_secret::ProtectedSecret::from_str("1234"),
        &batch,
        &["doc-1".to_owned()],
        false,
    )
    .expect("el lote empieza aunque el elemento no se atienda");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].signature(), None);
    assert!(results[0].description().is_some());
}
