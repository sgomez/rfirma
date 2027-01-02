//! La cofirma: un firmante CAdES más sobre el contenido de la firma que llega, o sobre la huella que ya lleva si es explícita.

use ::rades::cades::{self, Content, DecodedSignature, Options, PendingSignature, Signer};
use ::rades::{Certificate, DigestAlgorithm, SignatureAlgorithm, SigningTime};

use super::algorithm::digest_oid;
use super::rades_failed;
use crate::signing::domain::bridge::{BridgeError, DataRejection};

pub(super) fn pending(
    signature: &[u8],
    signer: &Certificate,
    algorithm: SignatureAlgorithm,
    signing_time: SigningTime,
    options: &Options,
) -> Result<PendingSignature, BridgeError> {
    let previous = previous_signature(signature)?;
    let content = match (previous.content(), algorithm.digest_algorithm()) {
        (None, Some(digest)) => Some(signed_digest(&previous, digest)?),
        _ => None,
    };
    cades::co_sign(signature, content, signer, algorithm, signing_time, options)
        .map_err(|error| unless_archived(error, "cofirmar"))
}

/// La firma que llega para multifirmarla.
pub(super) fn previous_signature(signature: &[u8]) -> Result<DecodedSignature, BridgeError> {
    cades::decode(signature)
        .map_err(|error| BridgeError::DataRejected(DataRejection::NoSignData, error.to_string()))
}

/// El fallo de rades, que con un sello de archivo dice qué operación no admite.
pub(super) fn unless_archived(error: ::rades::Error, operation: &str) -> BridgeError {
    match error {
        ::rades::Error::ArchiveTimeStamp => {
            BridgeError::NotSupported(format!("{operation} una firma con sello de archivo"))
        }
        other => rades_failed(other),
    }
}

/// La huella del contenido que firmó un firmante anterior; la de una contrafirma no vale, porque es de otra firma.
fn signed_digest(
    previous: &DecodedSignature,
    algorithm: DigestAlgorithm,
) -> Result<Content<'_>, BridgeError> {
    let wanted = digest_oid(algorithm);
    previous
        .signers()
        .iter()
        .filter(|signer| Some(signer.digest_algorithm().oid()) == wanted)
        .find_map(Signer::message_digest)
        .map(|digest| Content::Digest { algorithm, digest })
        .ok_or_else(|| {
            BridgeError::DataRejected(
                DataRejection::SignWithoutData,
                format!("la firma explícita no trae ninguna huella {algorithm} del documento"),
            )
        })
}
