//! La contrafirma: un firmante CAdES sobre el valor de firma de cada hoja, o de cada firmante del árbol.

use std::collections::BTreeMap;

use ::rades::cades::{self, Options, PendingSignature, Signer, SignerPath};
use ::rades::{Certificate, SignatureAlgorithm, SigningTime};

use super::admission::TARGET;
use super::cosign::{previous_signature, unless_archived};
use crate::signing::domain::bridge::BridgeError;

/// A quién se contrafirma.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Leafs,
    Tree,
}

impl Target {
    pub(super) fn of(parameters: &BTreeMap<String, String>) -> Result<Self, BridgeError> {
        let declared = parameters.get(TARGET).map_or("", String::as_str);
        match declared.trim().to_ascii_lowercase().as_str() {
            "" | "leafs" => Ok(Self::Leafs),
            "tree" => Ok(Self::Tree),
            _ => Err(BridgeError::NotSupported(format!("{TARGET}={declared}"))),
        }
    }

    fn paths_in(self, signers: &[Signer]) -> Vec<SignerPath> {
        let mut chosen = Vec::new();
        for (position, signer) in signers.iter().enumerate() {
            self.choose(signer, SignerPath::signer(position), &mut chosen);
        }
        chosen
    }

    fn choose(self, signer: &Signer, path: SignerPath, chosen: &mut Vec<SignerPath>) {
        let countersignatures = signer.countersignatures();
        for (position, countersignature) in countersignatures.iter().enumerate() {
            let path = path.clone().countersignature(position);
            self.choose(countersignature, path, chosen);
        }
        if self == Self::Tree || countersignatures.is_empty() {
            chosen.push(path);
        }
    }
}

pub(super) fn pending(
    signature: &[u8],
    target: Target,
    signer: &Certificate,
    algorithm: SignatureAlgorithm,
    signing_time: SigningTime,
    options: &Options,
) -> Result<PendingSignature, BridgeError> {
    let targets = target.paths_in(previous_signature(signature)?.signers());
    cades::countersign(
        signature,
        &targets,
        signer,
        algorithm,
        signing_time,
        options,
    )
    .map_err(|error| unless_archived(error, "contrafirmar"))
}
