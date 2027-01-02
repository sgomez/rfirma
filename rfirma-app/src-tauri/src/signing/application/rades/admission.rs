//! Qué claves de `extraParams` admite rades según el formato y la operación.

use std::collections::BTreeMap;

use crate::signing::domain::bridge::{BridgeError, Format, SignatureOperation};
use crate::signing::domain::config::ALLOW_UNREGISTERED_KEY;
use crate::site::domain::protocol::{forget_the_box, pairs_of};

pub(super) const ASICS_FILENAME: &str = "asicsFilename";
pub(super) const MODE: &str = "mode";
pub(super) const TARGET: &str = "target";
pub(super) const ONLY_THE_SIGNER: &str = "includeOnlySignningCertificate";
pub(super) const PRECALCULATED_HASH: &str = "precalculatedHashAlgorithm";
pub(super) const CONTENT_TYPE_OID: &str = "contentTypeOid";
pub(super) const CONTENT_DESCRIPTION: &str = "contentDescription";
pub(super) const INCLUDE_MIME_TYPE: &str = "includeMimeTypeAttribute";
pub(super) const MIME_TYPE: &str = "mimeType";
pub(super) const EXP_POLICY: &str = "expPolicy";
pub(super) const POLICY_IDENTIFIER: &str = "policyIdentifier";
pub(super) const POLICY_HASH: &str = "policyIdentifierHash";
pub(super) const POLICY_HASH_ALGORITHM: &str = "policyIdentifierHashAlgorithm";
pub(super) const POLICY_QUALIFIER: &str = "policyQualifier";
pub(super) const COMMITMENTS: &str = "commitmentTypeIndications";
pub(super) const COMMITMENT_PREFIX: &str = "commitmentTypeIndication";
pub(super) const COMMITMENT_IDENTIFIER: &str = "Identifier";
pub(super) const COMMITMENT_QUALIFIERS: &str = "CommitmentTypeQualifiers";
pub(super) const CLAIMED_ROLES: &str = "signerClaimedRoles";
pub(super) const CITY: &str = "signatureProductionCity";
pub(super) const COUNTRY: &str = "signatureProductionCountry";
pub(super) const POSTAL_CODE: &str = "signatureProductionPostalCode";
const ALWAYS_TRUE: [&str; 2] = ["signingCertificateV2", "includeSigningTimeAttribute"];
/// Lo que atiende rFirma o solo lee un PDF del mismo lote, y el puente pasa por alto.
const ATTENDED_BEFORE_SIGNING: [&str; 13] = [
    "checkSignatures",
    ALLOW_UNREGISTERED_KEY,
    "format",
    "headless",
    "mandatoryCertSelection",
    "filter",
    "filters",
    "filenameExts",
    "filenameDescription",
    "filenameCurrentDir",
    "filenameSaveExts",
    "filenameSaveDescription",
    "filenameSaveCurrentDir",
];
const NUMBERED_FILTER_PREFIX: &str = "filters.";
const CMS_KEYS: [&str; 2] = [MODE, ONLY_THE_SIGNER];
const ALLOW_LT_SIGNATURE: &str = "allowSignLTSignature";
const ONLY_IN_A_FIRST_SIGNATURE: [&str; 1] = [PRECALCULATED_HASH];
const ONLY_IN_A_MULTISIGNATURE: [&str; 1] = [ALLOW_LT_SIGNATURE];
pub(super) const TSA_URL: &str = "tsaURL";
pub(super) const TSA_POLICY: &str = "tsaPolicy";
pub(super) const TSA_DIGEST: &str = "tsaHashAlgorithm";
pub(super) const TSA_USER: &str = "tsaUsr";
pub(super) const TSA_PASSWORD: &str = "tsaPwd";
pub(super) const TSA_REQUIRES_CERTIFICATE: &str = "tsaRequireCert";
const TSA_KEYS: [&str; 6] = [
    TSA_URL,
    TSA_POLICY,
    TSA_DIGEST,
    TSA_USER,
    TSA_PASSWORD,
    TSA_REQUIRES_CERTIFICATE,
];
const TSA_PREFIX: &str = "tsa";
const TSA_HOSTNAME_CHECK: &str = "verifyHostname";
/// Solo cuenta en un PDF.
const TSA_STAMP_KIND: &str = "tsType";
const ONLY_IN_A_COUNTERSIGNATURE: [&str; 1] = [TARGET];
/// Describen el contenido, que una contrafirma no firma.
const ABOUT_THE_CONTENT: [&str; 3] = [CONTENT_TYPE_OID, CONTENT_DESCRIPTION, MIME_TYPE];
const CADES_KEYS: [&str; 11] = [
    EXP_POLICY,
    POLICY_IDENTIFIER,
    POLICY_HASH,
    POLICY_HASH_ALGORITHM,
    POLICY_QUALIFIER,
    INCLUDE_MIME_TYPE,
    COMMITMENTS,
    CLAIMED_ROLES,
    CITY,
    COUNTRY,
    POSTAL_CODE,
];

/// Las claves que valen en un formato y una operación.
pub(super) struct AdmittedKeys {
    lists: &'static [&'static [&'static str]],
    /// Las que entran salvo que valgan `true`.
    never_true: &'static [&'static str],
    /// Si la operación no sella, diga lo que diga `tsaURL` (ADR-0030).
    ignores_the_tsa: bool,
}

pub(super) fn keys_of(
    format: Format,
    operation: SignatureOperation,
) -> Result<AdmittedKeys, BridgeError> {
    match (format, operation) {
        (Format::Cms, SignatureOperation::Sign) => Ok(AdmittedKeys {
            lists: &[&CMS_KEYS],
            never_true: &[],
            ignores_the_tsa: false,
        }),
        (Format::Cades, SignatureOperation::Sign) => Ok(AdmittedKeys {
            lists: &[
                &CMS_KEYS,
                &CADES_KEYS,
                &ABOUT_THE_CONTENT,
                &ONLY_IN_A_FIRST_SIGNATURE,
                &ALWAYS_TRUE,
            ],
            never_true: &[],
            ignores_the_tsa: false,
        }),
        (Format::Cades, SignatureOperation::Cosign) => Ok(AdmittedKeys {
            lists: &[
                &CMS_KEYS,
                &CADES_KEYS,
                &ABOUT_THE_CONTENT,
                &ONLY_IN_A_MULTISIGNATURE,
                &ALWAYS_TRUE,
            ],
            never_true: &[ALLOW_LT_SIGNATURE],
            ignores_the_tsa: true,
        }),
        (Format::Cades, SignatureOperation::Countersign) => Ok(AdmittedKeys {
            lists: &[
                &CMS_KEYS,
                &CADES_KEYS,
                &ONLY_IN_A_COUNTERSIGNATURE,
                &ONLY_IN_A_MULTISIGNATURE,
                &ALWAYS_TRUE,
            ],
            never_true: &[ALLOW_LT_SIGNATURE, INCLUDE_MIME_TYPE],
            ignores_the_tsa: true,
        }),
        (Format::CadesAsicS, SignatureOperation::Sign) => Ok(AdmittedKeys {
            lists: &[
                &CMS_KEYS,
                &CADES_KEYS,
                &ABOUT_THE_CONTENT,
                &[ASICS_FILENAME],
                &ALWAYS_TRUE,
            ],
            never_true: &[],
            ignores_the_tsa: false,
        }),
        _ => Err(BridgeError::UnsupportedOperation(format, operation)),
    }
}

impl AdmittedKeys {
    /// Las claves que cuentan; las de una TSA a la que no se pide sello se caen aquí (ADR-0030).
    pub(super) fn admit(
        &self,
        extra_params: &str,
    ) -> Result<BTreeMap<String, String>, BridgeError> {
        let mut parameters: BTreeMap<String, String> = pairs_of(extra_params).into_iter().collect();
        forget_the_box(&mut parameters);
        let stamps = !self.ignores_the_tsa
            && parameters
                .get(TSA_URL)
                .is_some_and(|url| !url.trim().is_empty());
        parameters.retain(|key, _| {
            key != TSA_STAMP_KIND
                && !is_attended_before_signing(key)
                && (stamps || !is_about_the_tsa(key))
        });
        for (key, value) in &parameters {
            let key_str = key.as_str();
            if !self.contains(key_str) {
                return Err(BridgeError::NotSupported(key.clone()));
            }
            let is_true = value.eq_ignore_ascii_case("true");
            if (ALWAYS_TRUE.contains(&key_str) && !is_true)
                || (self.never_true.contains(&key_str) && is_true)
            {
                return Err(BridgeError::NotSupported(format!("{key}={value}")));
            }
        }
        Ok(parameters)
    }

    fn contains(&self, key: &str) -> bool {
        if TSA_KEYS.contains(&key) {
            return true;
        }
        // Las claves indexadas entran con la que dice cuántas hay.
        let listed = if commitment_index(key).is_some() {
            COMMITMENTS
        } else {
            key
        };
        self.lists.iter().any(|keys| keys.contains(&listed))
    }
}

fn is_attended_before_signing(key: &str) -> bool {
    ATTENDED_BEFORE_SIGNING.contains(&key)
        || key
            .strip_prefix(NUMBERED_FILTER_PREFIX)
            .is_some_and(is_an_index)
}

fn is_about_the_tsa(key: &str) -> bool {
    key.starts_with(TSA_PREFIX) || key == TSA_HOSTNAME_CHECK
}

/// El índice, tal como viene escrito, de una clave de un compromiso.
pub(super) fn commitment_index(key: &str) -> Option<&str> {
    let tail = key.strip_prefix(COMMITMENT_PREFIX)?;
    let index = tail
        .strip_suffix(COMMITMENT_IDENTIFIER)
        .or_else(|| tail.strip_suffix(COMMITMENT_QUALIFIERS))?;
    is_an_index(index).then_some(index)
}

fn is_an_index(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
