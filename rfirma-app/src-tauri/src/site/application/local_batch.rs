//! El lote local ya consentido: el bucle por elemento con el ciclo de sede y `stoponerror` (`LocalBatchSigner.signLocalBatch`, 1.9.2).

use std::collections::BTreeMap;

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::signing::domain::bridge::Format;
use crate::site::application::counter_target::crossing_target;
use crate::site::application::errand::desk::{ErrandDesk, COUNTER_TARGET_KEY};
use crate::site::application::session::SiteRefusal;
use crate::site::domain::batch::{sha1_detail, LocalBatch, LocalBatchResult, LocalSingleSign};
use crate::site::domain::protocol::{
    refuse_a_countersignature_outside_cades_and_xades, AlgorithmReading, AskedAlgorithm, SafCode,
    SignatureRound,
};
use crate::site::domain::signing::SigningRefusal;
use crate::site::ports::{FilterEngine, PolicyEngine, SiteSigningRequest};

/// Caso de uso: firma cada elemento del lote local, por el asa de su documento de paso, con el ciclo de sede y `stoponerror`.
pub fn signed_local_batch<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    certificate: &TokenCertificate,
    secret: &ProtectedSecret,
    batch: &LocalBatch,
    documents: &[String],
    sha1_allowed: bool,
) -> Result<Vec<LocalBatchResult>, SiteRefusal> {
    if batch.signs().is_empty() {
        return Err(SiteRefusal::LocalBatch(
            "el lote local no declara ninguna firma".to_owned(),
        ));
    }

    let algorithm = match AskedAlgorithm::read(batch.algorithm()) {
        AlgorithmReading::Attended(algorithm) => algorithm,
        AlgorithmReading::Sha1 if sha1_allowed => AskedAlgorithm::Sha1,
        AlgorithmReading::Sha1 => {
            return Err(SiteRefusal::Signing(SigningRefusal {
                code: SafCode::LocalBatchSign,
                situation: "sha1".to_owned(),
                detail: sha1_detail(batch.algorithm()),
                attempts_left: None,
            }))
        }
        AlgorithmReading::Unrecognized => {
            return Err(SiteRefusal::LocalBatch(format!(
                "el lote local pide un algoritmo que no se reconoce: {}",
                batch.algorithm()
            )))
        }
    };

    let mut results = Vec::with_capacity(batch.signs().len());
    let mut stopped = false;

    for (sign, document) in batch.signs().iter().zip(documents) {
        if stopped {
            results.push(LocalBatchResult::skipped(sign.id()));
            continue;
        }

        match sign_one(desk, certificate, algorithm, secret, sign, document) {
            Ok(signature) => results.push(LocalBatchResult::signed(sign.id(), signature)),
            Err(ItemFailure::OfTheCard(refusal)) => return Err(SiteRefusal::Signing(refusal)),
            Err(ItemFailure::OfTheItem(refusal)) => {
                results.push(LocalBatchResult::failed(sign.id(), refusal.description()));
                if batch.stops_on_error() {
                    let last = results.len() - 1;
                    for previous in &mut results[..last] {
                        previous.skip();
                    }
                    stopped = true;
                }
            }
        }
    }

    Ok(results)
}

/// Por qué no salió la firma de un elemento: el elemento mismo, o la tarjeta, que corta el lote entero (ADR-0047).
enum ItemFailure {
    OfTheItem(SiteRefusal),
    OfTheCard(SigningRefusal),
}

impl From<SiteRefusal> for ItemFailure {
    fn from(refusal: SiteRefusal) -> Self {
        Self::OfTheItem(refusal)
    }
}

/// El ciclo de una firma para un elemento: abre, firma con el secreto ya conocido y cierra.
fn sign_one<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    certificate: &TokenCertificate,
    algorithm: AskedAlgorithm,
    secret: &ProtectedSecret,
    sign: &LocalSingleSign,
    document: &str,
) -> Result<Vec<u8>, ItemFailure> {
    refuse_a_countersignature_outside_cades_and_xades(sign.round(), sign.effective_format())
        .map_err(|refusal| SiteRefusal::LocalBatch(refusal.to_string()))?;
    let format = Format::from(sign.effective_format());

    let mut from_the_site: BTreeMap<String, String> = sign.extra_params().iter().cloned().collect();
    if let SignatureRound::Counter { target } = sign.round() {
        from_the_site.insert(
            COUNTER_TARGET_KEY.to_owned(),
            crossing_target(format, target, sign.declared_target()),
        );
    }

    desk.neighbours
        .begin(SiteSigningRequest {
            document,
            certificate,
            format,
            algorithm,
            operation: sign.round().into(),
            from_the_site: &from_the_site,
            allow_unregistered_signatures: false,
        })
        .map_err(SiteRefusal::from)?;

    desk.neighbours
        .sign_on_token(secret)
        .map_err(ItemFailure::OfTheCard)?;

    let signed = desk.neighbours.finish().map_err(SiteRefusal::from)?;
    Ok(signed.signature)
}

#[cfg(test)]
mod tests;
