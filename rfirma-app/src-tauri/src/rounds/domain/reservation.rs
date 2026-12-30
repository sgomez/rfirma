//! La reserva: el turno que toma quien va a firmar, con la versión sobre la que firma y cuándo caduca.

use serde::{Deserialize, Serialize};

use super::error::{RoundError, Situation};
use super::version::is_a_sha256;

/// Lo más que ocupa una reserva sin cifrar, en bytes.
pub const LARGEST_RESERVATION: usize = 1024;

/// Cuánto puede adelantarse la fecha de una reserva al reloj de Google, en segundos.
const CLOCK_MARGIN: u64 = 60;

const LONGEST_NONCE: usize = 64;

/// Lo que se escribe, cifrado, en un fichero de reserva.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reservation {
    /// La posición de quien va a firmar entre los firmantes.
    pub signer: usize,
    /// El SHA-256 de la versión sobre la que se firma, en hexadecimal.
    pub base: String,
    /// Cuándo se tomó, en segundos desde 1970 según Google.
    pub at: u64,
    /// Lo que la distingue de otra igual.
    pub nonce: String,
}

impl Reservation {
    /// Una reserva nueva sobre la versión con ese SHA-256, tomada a esa hora de Google.
    pub fn taken(signer: usize, base: String, at: u64) -> Result<Self, RoundError> {
        let nonce = getrandom::u64()
            .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))?;
        Ok(Self {
            signer,
            base,
            at,
            nonce: format!("{nonce:016x}"),
        })
    }

    /// La reserva de una ronda de tantos firmantes, o nada si no se entiende.
    pub fn read(content: &[u8], signers: usize) -> Option<Self> {
        if content.len() > LARGEST_RESERVATION {
            return None;
        }
        serde_json::from_slice::<Self>(content).ok().filter(|read| {
            read.signer < signers && is_a_sha256(&read.base) && read.nonce.len() <= LONGEST_NONCE
        })
    }

    /// Hasta cuándo la respetan los demás, que esperan un diez por ciento más de lo que dura.
    pub fn ends_at(&self, lasts: u64) -> u64 {
        self.at.saturating_add(lasts + lasts / 10)
    }

    /// Si quien la tomó ya no puede empezar a subir su firma a esa hora de Google.
    pub fn is_overdue(&self, lasts: u64, now: u64) -> bool {
        now > self.at.saturating_add(lasts)
    }

    /// Si ya no vale para los demás a esa hora de Google.
    pub fn has_expired(&self, lasts: u64, now: u64) -> bool {
        self.at > now.saturating_add(CLOCK_MARGIN) || now > self.ends_at(lasts)
    }
}

#[cfg(test)]
mod tests;
