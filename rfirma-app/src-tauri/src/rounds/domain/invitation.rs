//! La invitación: el JSON cifrado con lo necesario para firmar en una ronda; no lleva la clave ni ningún correo.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::error::{RoundError, Situation};
use super::round::{to_sign, turns_for, LIFETIME_SECONDS, LONGEST_NAME, MOST_SIGNERS};
use super::version::is_a_sha256;

/// La versión del formato que escribe este rFirma.
pub const FORMAT_VERSION: u32 = 1;

/// Lo más que ocupa una invitación sin cifrar, en bytes.
pub const LARGEST_INVITATION: usize = 512 * 1024;

const LONGEST_URL: usize = 4096;

/// Lo que puede durar una reserva, en segundos.
const RESERVATION_RANGE: RangeInclusive<u64> = 1..=60 * 60;

/// Lo que dice la invitación de una ronda.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    /// La versión del formato.
    pub version: u32,
    /// El nombre del documento.
    pub document_name: String,
    /// El SHA-256 del original sin cifrar, en hexadecimal.
    pub sha256: String,
    /// El identificador en Drive del original cifrado.
    pub original: String,
    /// Los nombres de quienes firman.
    pub signers: Vec<String>,
    /// La posición en `signers` de quien organiza, si firma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organizer: Option<usize>,
    /// Cuándo se creó, en segundos desde 1970 según Google.
    pub created_at: u64,
    /// Cuánto dura una reserva, en segundos.
    pub reservation_seconds: u64,
    /// Las parejas de reserva y firma, en el orden en que se gastan.
    pub turns: Vec<Turn>,
}

impl Invitation {
    /// La invitación de un desconocido, si tiene la forma que escribe rFirma y sus URL son de ese origen.
    pub fn read(content: &[u8], upload_origin: &str) -> Result<Self, RoundError> {
        let refused = |what: &str| Err(RoundError::new(Situation::LinkGone, what));
        if content.len() > LARGEST_INVITATION {
            return refused("la invitacion es demasiado grande");
        }
        if declared_version(content).is_some_and(|version| version > u64::from(FORMAT_VERSION)) {
            return Err(RoundError::new(
                Situation::NewerAppNeeded,
                "la invitacion es de un formato mas nuevo",
            ));
        }
        // El mensaje de serde repite lo que lee, que puede ser un nombre o una URL.
        let Ok(invitation) = serde_json::from_slice::<Self>(content) else {
            return refused("la invitacion no se entiende");
        };
        if invitation.version != FORMAT_VERSION {
            return refused("la invitacion es de otra version");
        }
        if !invitation.is_well_formed() {
            return refused("la invitacion no tiene la forma esperada");
        }
        if !invitation
            .work_files()
            .all(|file| is_a_url_of(upload_origin, &file.upload_url))
        {
            return refused("la invitacion lleva una direccion que no es de Google");
        }
        Ok(invitation)
    }

    fn is_well_formed(&self) -> bool {
        self.signers.len() <= MOST_SIGNERS
            && to_sign(self.signers.len(), self.organizer) > 0
            && self
                .organizer
                .is_none_or(|organizer| organizer < self.signers.len())
            && self.signers.iter().all(|name| is_a_name(name))
            && is_a_name(&self.document_name)
            && is_a_sha256(&self.sha256)
            && RESERVATION_RANGE.contains(&self.reservation_seconds)
            && self.turns.len() == turns_for(self.signers.len(), self.organizer)
            && self.names_each_file_once()
    }

    fn names_each_file_once(&self) -> bool {
        let mut seen = BTreeSet::new();
        std::iter::once(self.original.as_str())
            .chain(self.work_files().map(|file| file.id.as_str()))
            .all(|id| is_a_file_id(id) && seen.insert(id))
    }

    fn work_files(&self) -> impl Iterator<Item = &WorkFile> {
        self.turns
            .iter()
            .flat_map(|turn| [&turn.reservation, &turn.signature])
    }

    /// Hasta cuándo sirve, en segundos desde 1970.
    pub fn expires_at(&self) -> u64 {
        self.created_at.saturating_add(LIFETIME_SECONDS)
    }
}

/// Se lee antes que lo demás, que en otro formato puede no entenderse (ADR-0056).
fn declared_version(content: &[u8]) -> Option<u64> {
    let invitation: serde_json::Value = serde_json::from_slice(content).ok()?;
    invitation.get("version")?.as_u64()
}

/// Una pareja de ficheros de un solo uso.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// Donde se escribe la reserva.
    pub reservation: WorkFile,
    /// Donde se escribe la firma.
    pub signature: WorkFile,
}

/// Un fichero que se escribe una vez y sin cuenta.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkFile {
    /// Su identificador en Drive, con el que se lee.
    pub id: String,
    /// La URL de subida reanudable con la que se escribe.
    pub upload_url: String,
}

/// Si puede ser el identificador de un fichero de Drive.
pub fn is_a_file_id(text: &str) -> bool {
    (20..=100).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

fn is_a_name(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= LONGEST_NAME
}

/// La barra que sigue al origen descarta otro puerto, otro usuario y un dominio más largo.
fn is_a_url_of(origin: &str, url: &str) -> bool {
    url.len() <= LONGEST_URL
        && url.bytes().all(|byte| byte.is_ascii_graphic())
        && url
            .strip_prefix(origin)
            .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests;
