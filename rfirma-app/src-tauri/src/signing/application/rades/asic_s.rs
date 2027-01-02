//! El contenedor CAdES-ASiC-S: el documento y, separada, su firma CAdES; el `mode` no cuenta.

use std::collections::BTreeMap;

use ::rades::asic::{AsicError, Container, DataObject};
use ::rades::cades::Options;
use ::rades::{Certificate, SignatureAlgorithm, SigningTime};

use super::admission::{ASICS_FILENAME, MIME_TYPE};
use super::{rades_failed, Pending};
use crate::signing::domain::bridge::BridgeError;
use crate::site::domain::protocol::type_of;

pub(super) fn pending_of(
    parameters: &BTreeMap<String, String>,
    document: &[u8],
    signer: &Certificate,
    algorithm: SignatureAlgorithm,
    signing_time: SigningTime,
    options: &Options,
) -> Result<Pending, BridgeError> {
    let detected = type_of(document);
    let name = parameters
        .get(ASICS_FILENAME)
        .cloned()
        .unwrap_or_else(|| format!("dataobject.{}", detected.extension()));
    let mime_type = parameters
        .get(MIME_TYPE)
        .filter(|declared| !declared.is_empty())
        .map_or(detected.mime_type(), String::as_str);
    let data_object = DataObject::new(name, mime_type, document);
    Container::new_s(data_object)
        .map_err(refused_name)?
        .sign_cades(signer, algorithm, signing_time, options)
        .map(|pending| Pending::AsicS(Box::new(pending)))
        .map_err(rades_failed)
}

fn refused_name(error: ::rades::Error) -> BridgeError {
    match error {
        ::rades::Error::Asic(AsicError::InvalidName { name }) => {
            BridgeError::NotSupported(format!("{ASICS_FILENAME}={name}"))
        }
        other => rades_failed(other),
    }
}
