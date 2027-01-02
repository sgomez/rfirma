//! El ciclo de prefirma y postfirma de rades, sin estado entre las dos fases salvo la sesión sellada (ADR-0016).

use std::collections::BTreeMap;

use ::rades::cades::{self, Certificates, Content};
use ::rades::{Certificate, DigestAlgorithm, SignatureValue, SigningTime};
use serde::{Deserialize, Serialize};

use super::admission::{keys_of, MODE, ONLY_THE_SIGNER, PRECALCULATED_HASH};
use super::algorithm::{digest_algorithm, rades_algorithm};
use super::options::options_of;
use super::{asic_s, Pending};
use super::{decoded, rades_failed, Rades};
use crate::signing::domain::bridge::{
    BridgeError, Format, PostSignRequest, PreSignBlock, PreSignRequest, PreSignature,
    SignatureOperation,
};
use crate::signing::domain::SessionSeal;
use crate::signing::ports::Bridge;

const CHAIN_SEPARATOR: char = ';';

/// Lo que la postfirma necesita para rehacer la fase 1, ya que no recibe ni `extraParams` ni algoritmo.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    signing_time: u64,
    algorithm: String,
    extra_params: String,
}

impl Bridge for Rades {
    fn presign(&self, request: PreSignRequest<'_>) -> Result<PreSignature, BridgeError> {
        let session = Session {
            signing_time: (self.unix_seconds)(),
            algorithm: request.algorithm.to_owned(),
            extra_params: request.extra_params.to_owned(),
        };
        let data_to_sign = phase_one(
            request.format,
            request.operation,
            &session,
            request.document_b64,
            request.certificate_chain_b64,
        )?;
        let session = serde_json::to_string(&session)
            .map_err(|error| BridgeError::Failed(error.to_string()))?;
        Ok(PreSignature {
            stamp: seal_of(&session),
            session,
            blocks: vec![PreSignBlock {
                id: hex_sha256(&data_to_sign),
                pre: data_to_sign,
            }],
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
            SignatureOperation::Sign,
            &session,
            request.document_b64,
            request.certificate_chain_b64,
        )?;
        let [signed] = sealed.signed() else {
            return Err(BridgeError::MalformedResponse(format!(
                "una firma CMS lleva un PKCS#1, y llegaron {}",
                sealed.signed().len()
            )));
        };
        let [data_to_sign] = pending.data_to_sign() else {
            return Err(BridgeError::Failed(
                "rades pide más de un bloque".to_owned(),
            ));
        };
        if signed.id() != hex_sha256(data_to_sign.bytes()) {
            return Err(BridgeError::Failed(
                "los datos a firmar no son los que firmó el token".to_owned(),
            ));
        }
        let value = decoded(signed.pkcs1_b64(), "el PKCS#1")?;
        pending.complete(&[SignatureValue::new(value)])
    }
}

fn phase_one(
    format: Format,
    operation: SignatureOperation,
    session: &Session,
    document_b64: &str,
    chain_b64: &str,
) -> Result<Vec<u8>, BridgeError> {
    let pending = pending_of(format, operation, session, document_b64, chain_b64)?;
    match pending.data_to_sign() {
        [only] => Ok(only.bytes().to_vec()),
        blocks => Err(BridgeError::Failed(format!(
            "rades pide {} bloques y {format} firma uno",
            blocks.len()
        ))),
    }
}

fn pending_of(
    format: Format,
    operation: SignatureOperation,
    session: &Session,
    document_b64: &str,
    chain_b64: &str,
) -> Result<Pending, BridgeError> {
    let algorithm = rades_algorithm(&session.algorithm)?;
    let format = signed_as(format, operation, algorithm.digest_algorithm());
    let keys = keys_of(format, operation)?;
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
    let options = || {
        options_of(&parameters, algorithm.digest_algorithm())
            .map(|options| options.certificates(certificates.clone()))
    };
    if format == Format::CadesAsicS {
        return asic_s::pending_of(
            &parameters,
            &document,
            &signer,
            algorithm,
            signing_time,
            &options()?,
        );
    }
    let content = content_of(&parameters, &document, algorithm.digest_algorithm())?;
    match format {
        Format::Cades => cades::sign(content, &signer, algorithm, signing_time, &options()?),
        _ => cades::sign_bare(content, &signer, algorithm, signing_time, &certificates),
    }
    .map(|pending| Pending::Cades(Box::new(pending)))
    .map_err(rades_failed)
}

/// Un CMS con SHA-1 sale como CAdES: `sign_bare` no lo admite.
fn signed_as(
    format: Format,
    operation: SignatureOperation,
    digest: Option<DigestAlgorithm>,
) -> Format {
    match (format, operation, digest) {
        (Format::Cms, SignatureOperation::Sign, Some(DigestAlgorithm::Sha1)) => Format::Cades,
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
    match parameters.get(MODE).map(String::as_str) {
        None | Some("implicit") => Ok(Content::Attached(document)),
        Some("explicit") => Ok(Content::Detached(document)),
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
