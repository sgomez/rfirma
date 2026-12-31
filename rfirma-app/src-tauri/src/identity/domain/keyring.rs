//! Lo que rFirma guarda en el llavero: el nombre de cada secreto (`KeyringEntry`), el PIN del Almacén de rFirma (`generate_pin`) y por qué el llavero no responde (`KeyringError`) (ADR-0034).

use std::fmt;

use super::protected_secret::ProtectedSecret;

/// Bytes de aleatoriedad del PIN generado (256 bits), antes de codificarlo en hexadecimal.
const PIN_RANDOM_BYTES: usize = 32;

/// Genera un PIN nuevo para el Almacén de rFirma: aleatorio, largo, listo para guardarlo en el llavero.
pub fn generate_pin() -> ProtectedSecret {
    let mut bytes = [0u8; PIN_RANDOM_BYTES];
    getrandom::fill(&mut bytes).expect("el generador de aleatoriedad del sistema no falla");
    ProtectedSecret::from_str(&as_hex(&bytes))
}

fn as_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// El nombre de un secreto de rFirma en el llavero: queda a la vista, así que nunca lleva el secreto.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyringEntry(String);

impl KeyringEntry {
    /// Un secreto con ese nombre, que distingue mayúsculas de minúsculas.
    pub fn named(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// El PIN del Almacén de rFirma; cambiar su nombre deja sin abrir los almacenes ya instalados.
    pub fn store_pin() -> Self {
        Self::named("almacen-pin")
    }

    /// La clave que cifra los demás secretos en su fichero; cambiar su nombre los da por perdidos (ADR-0010).
    pub fn master_key() -> Self {
        Self::named("secrets-key")
    }

    /// El nombre, sin el prefijo de rFirma que pone cada plataforma.
    pub fn name(&self) -> &str {
        &self.0
    }
}

/// Por qué el llavero del escritorio no hizo lo que se le pidió.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyringError {
    /// No hay portal de secretos ni Secret Service disponible.
    NoKeyring,
    /// El llavero está disponible pero no tiene el PIN, o lo perdió.
    PinMissing,
    /// La persona no dio acceso al llavero: canceló su ventana de desbloqueo.
    AccessDenied,
    /// El llavero respondió pero no entregó la clave: sin colección `login`, por ejemplo con inicio automático.
    KeyNotDelivered,
}

impl fmt::Display for KeyringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoKeyring => write!(f, "no hay llavero del escritorio disponible"),
            Self::PinMissing => write!(f, "el llavero no tiene el PIN del almacén"),
            Self::AccessDenied => write!(f, "la persona no dio acceso al llavero"),
            Self::KeyNotDelivered => write!(f, "el llavero no entregó la clave"),
        }
    }
}

impl std::error::Error for KeyringError {}

#[cfg(test)]
mod tests;
