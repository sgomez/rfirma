//! El ciclo de prefirma y postfirma de rades, sin estado entre las dos fases salvo la sesión sellada (ADR-0016).

use std::collections::BTreeMap;

use ::rades::cades::{self, Certificates, Content};
use ::rades::{Certificate, DigestAlgorithm, SignatureValue, SigningTime};
use serde::{Deserialize, Serialize};

use super::admission::{keys_of, MODE, ONLY_THE_SIGNER, PRECALCULATED_HASH};
use super::algorithm::{digest_algorithm, rades_algorithm};
use super::cosign;
use super::countersign::{self, Target};
use super::options::options_of;
use super::timestamp::Stamp;
use super::{asic_s, Pending};
use super::{decoded, rades_failed, Rades};
use crate::signing::domain::bridge::{
    BridgeError, Format, PostSignRequest, PreSignBlock, PreSignRequest, PreSignature,
    SignatureOperation, SignedBlock,
};
use crate::signing::domain::SessionSeal;
use crate::signing::ports::Bridge;

const CHAIN_SEPARATOR: char = ';';

/// Lo que la postfirma necesita para rehacer la fase 1, ya que no recibe ni `extraParams` ni algoritmo.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    #[serde(with = "SealedOperation")]
    operation: SignatureOperation,
    signing_time: u64,
    algorithm: String,
    extra_params: String,
}

/// Cómo se escribe la operación en la sesión.
#[derive(Serialize, Deserialize)]
#[serde(remote = "SignatureOperation", rename_all = "camelCase")]
enum SealedOperation {
    Sign,
    Cosign,
    Countersign,
}

impl Bridge for Rades {
    fn presign(&self, request: PreSignRequest<'_>) -> Result<PreSignature, BridgeError> {
        let session = Session {
            operation: request.operation,
            signing_time: (self.unix_seconds)(),
            algorithm: request.algorithm.to_owned(),
            extra_params: request.extra_params.to_owned(),
        };
        let pending = pending_of(
            request.format,
            &session,
            request.document_b64,
            request.certificate_chain_b64,
        )?;
        self.stamp_of(request.format, &session)?;
        let session = serde_json::to_string(&session)
            .map_err(|error| BridgeError::Failed(error.to_string()))?;
        Ok(PreSignature {
            stamp: seal_of(&session),
            session,
            blocks: blocks_of(&pending),
        })
    }

    fn postsign(&self, request: PostSignRequest<'_>) -> Result<Vec<u8>, BridgeError> {
        let sealed = request.sealed;
        if *sealed.stamp() != seal_of(sealed.session()) {
            return Err(BridgeError::Failed(
                "la sesión no es la que selló la prefirma".to_owned(),
            ));
        }
        let session: Session = serde_json::from_str(sealed.session())
            .map_err(|error| BridgeError::MalformedResponse(error.to_string()))?;
        let pending = pending_of(
            request.format,
            &session,
            request.document_b64,
            request.certificate_chain_b64,
        )?;
        let stamp = self.stamp_of(request.format, &session)?;
        let values = values_for(&blocks_of(&pending), sealed.signed())?;
        pending.complete(&values, stamp.as_ref())
    }
}

impl Rades {
    fn stamp_of(
        &self,
        format: Format,
        session: &Session,
    ) -> Result<Option<Stamp<'_>>, BridgeError> {
        let digest = rades_algorithm(&session.algorithm)?.digest_algorithm();
        let format = signed_as(format, session.operation, digest);
        let parameters = keys_of(format, session.operation)?.admit(&session.extra_params)?;
        Stamp::requested_in(&parameters, self.authority.as_deref())
    }
}

/// Un bloque por dato a firmar; la posición distingue a dos con la misma huella.
fn blocks_of(pending: &Pending) -> Vec<PreSignBlock> {
    pending
        .data_to_sign()
        .iter()
        .enumerate()
        .map(|(position, data)| PreSignBlock {
            id: format!("{position}-{}", hex_sha256(data.bytes())),
            pre: data.bytes().to_vec(),
        })
        .collect()
}

/// El valor de cada bloque, en el orden de los bloques y casado por identificador.
fn values_for(
    blocks: &[PreSignBlock],
    signed: &[SignedBlock],
) -> Result<Vec<SignatureValue>, BridgeError> {
    if signed.len() != blocks.len() {
        return Err(BridgeError::MalformedResponse(format!(
            "la firma pide {} PKCS#1, y llegaron {}",
            blocks.len(),
            signed.len()
        )));
    }
    blocks
        .iter()
        .map(|block| {
            let matching = signed
                .iter()
                .find(|signed| signed.id() == block.id())
                .ok_or_else(|| {
                    BridgeError::Failed(
                        "los datos a firmar no son los que firmó el token".to_owned(),
                    )
                })?;
            decoded(matching.pkcs1_b64(), "el PKCS#1").map(SignatureValue::new)
        })
        .collect()
}

fn pending_of(
    format: Format,
    session: &Session,
    document_b64: &str,
    chain_b64: &str,
) -> Result<Pending, BridgeError> {
    let algorithm = rades_algorithm(&session.algorithm)?;
    let digest = algorithm.digest_algorithm();
    let format = signed_as(format, session.operation, digest);
    let keys = keys_of(format, session.operation)?;
    let parameters = keys.admit(&session.extra_params)?;
    let document = decoded(document_b64, "el documento")?;
    let mut chain = chain_of(chain_b64)?;
    if chain.is_empty() {
        return Err(BridgeError::InvalidArgument("la cadena de certificados"));
    }
    let signer = chain.remove(0);
    let certificates = if parameters
        .get(ONLY_THE_SIGNER)
        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    {
        Certificates::Signer
    } else {
        Certificates::Chain(chain)
    };
    let signing_time =
        SigningTime::from_unix_seconds(session.signing_time).map_err(rades_failed)?;
    if format == Format::CadesAsicS {
        let options = options_of(&parameters, digest)?.certificates(certificates);
        return asic_s::pending_of(
            &parameters,
            &document,
            &signer,
            algorithm,
            signing_time,
            &options,
        );
    }
    if format != Format::Cades {
        let content = content_of(&parameters, &document, digest)?;
        return cades::sign_bare(content, &signer, algorithm, signing_time, &certificates)
            .map(in_a_cms)
            .map_err(rades_failed);
    }
    let options = options_of(&parameters, digest)?.certificates(certificates);
    match session.operation {
        SignatureOperation::Sign => {
            let content = content_of(&parameters, &document, digest)?;
            cades::sign(content, &signer, algorithm, signing_time, &options)
                .map(in_a_cms)
                .map_err(rades_failed)
        }
        SignatureOperation::Cosign => {
            is_explicit(&parameters)?;
            cosign::pending(&document, &signer, algorithm, signing_time, &options).map(in_a_cms)
        }
        SignatureOperation::Countersign => {
            is_explicit(&parameters)?;
            let target = Target::of(&parameters)?;
            countersign::pending(
                &document,
                target,
                &signer,
                algorithm,
                signing_time,
                &options,
            )
            .map(in_a_cms)
        }
    }
}

fn in_a_cms(pending: cades::PendingSignature) -> Pending {
    Pending::Cades(Box::new(pending))
}

/// Un CMS sale como CAdES con SHA-1, que `sign_bare` no admite, y al multifirmar, como con el puente.
fn signed_as(
    format: Format,
    operation: SignatureOperation,
    digest: Option<DigestAlgorithm>,
) -> Format {
    match (format, operation, digest) {
        (Format::Cms, SignatureOperation::Sign, Some(DigestAlgorithm::Sha1))
        | (Format::Cms, SignatureOperation::Cosign | SignatureOperation::Countersign, _) => {
            Format::Cades
        }
        _ => format,
    }
}

fn content_of<'a>(
    parameters: &BTreeMap<String, String>,
    document: &'a [u8],
    signed_with: Option<DigestAlgorithm>,
) -> Result<Content<'a>, BridgeError> {
    if let Some(name) = parameters.get(PRECALCULATED_HASH) {
        let algorithm = digest_algorithm(name)?;
        if Some(algorithm) != signed_with {
            return Err(BridgeError::NotSupported(format!(
                "{PRECALCULATED_HASH}={name}"
            )));
        }
        return Ok(Content::Digest {
            algorithm,
            digest: document,
        });
    }
    Ok(if is_explicit(parameters)? {
        Content::Detached(document)
    } else {
        Content::Attached(document)
    })
}

fn is_explicit(parameters: &BTreeMap<String, String>) -> Result<bool, BridgeError> {
    match parameters.get(MODE).map(String::as_str) {
        None | Some("implicit") => Ok(false),
        Some("explicit") => Ok(true),
        Some(other) => Err(BridgeError::NotSupported(format!("{MODE}={other}"))),
    }
}

fn chain_of(chain_b64: &str) -> Result<Vec<Certificate>, BridgeError> {
    chain_b64
        .split(CHAIN_SEPARATOR)
        .filter(|one| !one.is_empty())
        .map(|one| {
            Certificate::from_der(&decoded(one, "un certificado de la cadena")?)
                .map_err(rades_failed)
        })
        .collect()
}

/// El sello se deriva de la sesión, así que alterarla entre las dos fases lo rompe (ADR-0016).
fn seal_of(session: &str) -> SessionSeal {
    SessionSeal::from_bridge(hex_sha256(session.as_bytes()))
}

fn hex_sha256(bytes: &[u8]) -> String {
    openssl::sha::sha256(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
