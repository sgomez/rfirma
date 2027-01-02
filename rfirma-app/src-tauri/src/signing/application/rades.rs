//! `Rades`, el `Bridge` de CMS, CAdES y CAdES-ASiC-S hecho en Rust sobre rades: prefirma y postfirma sin puente, y lo que rades no hace rechazado antes del PIN (ADR-0001, ADR-0016).

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;

use crate::signing::domain::bridge::{BridgeError, Format};

mod admission;
mod algorithm;
mod asic_s;
mod cosign;
mod countersign;
mod cycle;
mod options;

/// El `Bridge` de rades, con el reloj del que toma la hora de firma.
pub struct Rades {
    unix_seconds: fn() -> u64,
}

impl Rades {
    /// El de producción: la hora de firma, del reloj del sistema.
    pub fn on_the_system_clock() -> Self {
        Self {
            unix_seconds: || {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs())
            },
        }
    }

    /// Uno que firma siempre a la hora que da `unix_seconds`.
    pub fn at(unix_seconds: fn() -> u64) -> Self {
        Self { unix_seconds }
    }

    /// Si rades firma ese formato en lugar del puente.
    pub fn signs(format: Format) -> bool {
        matches!(format, Format::Cms | Format::Cades | Format::CadesAsicS)
    }
}

fn decoded(b64: &str, what: &'static str) -> Result<Vec<u8>, BridgeError> {
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| BridgeError::InvalidArgument(what))
}

fn rades_failed(error: ::rades::Error) -> BridgeError {
    BridgeError::Failed(error.to_string())
}

/// La firma a medias: un CMS suelto o el que va dentro de un ASiC-S.
enum Pending {
    Cades(Box<::rades::cades::PendingSignature>),
    AsicS(Box<::rades::asic::PendingSignature>),
}

impl Pending {
    fn data_to_sign(&self) -> &[::rades::DataToSign] {
        match self {
            Self::Cades(pending) => pending.data_to_sign(),
            Self::AsicS(pending) => pending.data_to_sign(),
        }
    }

    fn complete(self, values: &[::rades::SignatureValue]) -> Result<Vec<u8>, BridgeError> {
        match self {
            Self::Cades(pending) => (*pending).complete(values),
            Self::AsicS(pending) => (*pending).complete(values).map(|(container, _)| container),
        }
        .map_err(rades_failed)
    }
}

#[cfg(test)]
mod tests;
