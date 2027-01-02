//! `Rades`, el `Bridge` de CMS, CAdES y CAdES-ASiC-S hecho en Rust sobre rades: prefirma y postfirma sin puente, y lo que rades no hace rechazado antes del PIN (ADR-0001, ADR-0016).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;

use crate::signing::domain::bridge::{BridgeError, Format};
use crate::signing::ports::TimestampAuthority;
use timestamp::Stamp;

mod admission;
mod algorithm;
mod asic_s;
mod cosign;
mod countersign;
mod cycle;
mod options;
mod timestamp;

/// El `Bridge` de rades, con el reloj del que toma la hora de firma y quien llama a la TSA.
pub struct Rades {
    unix_seconds: fn() -> u64,
    authority: Option<Arc<dyn TimestampAuthority>>,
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
            authority: None,
        }
    }

    /// Uno que firma siempre a la hora que da `unix_seconds`.
    pub fn at(unix_seconds: fn() -> u64) -> Self {
        Self {
            unix_seconds,
            authority: None,
        }
    }

    /// El mismo, con quien llama a la TSA; sin nadie, pedir un sello falla en la prefirma (ADR-0030).
    pub fn stamping_with(self, authority: Option<Arc<dyn TimestampAuthority>>) -> Self {
        Self { authority, ..self }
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

    /// La firma entera, con el sello de tiempo si se pidió.
    fn complete(
        self,
        values: &[::rades::SignatureValue],
        stamp: Option<&Stamp<'_>>,
    ) -> Result<Vec<u8>, BridgeError> {
        match self {
            Self::Cades(pending) => {
                let signature = (*pending).complete(values).map_err(rades_failed)?;
                match stamp {
                    Some(stamp) => stamp.on_a_cms(&signature),
                    None => Ok(signature),
                }
            }
            Self::AsicS(pending) => {
                let (container, signature) = (*pending).complete(values).map_err(rades_failed)?;
                match stamp {
                    Some(stamp) => stamp.on_an_asic_s(&container, &signature),
                    None => Ok(container),
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
