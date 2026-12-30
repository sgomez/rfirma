//! La clave de una ronda y el enlace que la lleva: de ella sale la identidad de `age` que cifra todo lo que hay en Drive.

use std::fmt;
use std::str::FromStr;

use age::pq::Identity;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use bech32::{Bech32, Hrp};
use openssl::hash::MessageDigest;
use openssl::pkey::PKey;
use openssl::sign::Signer;
use zeroize::Zeroizing;

use super::error::{RoundError, Situation};
use super::version::sha256_of;

const DERIVATION: &[u8] = b"rfirma-ronda-v1";

/// La clave de la ronda, 128 bits que solo viajan en el enlace; su `Debug` no la enseña.
#[derive(Clone, PartialEq, Eq)]
pub struct RoundKey(Zeroizing<[u8; 16]>);

impl RoundKey {
    /// Una clave nueva, o ninguna si el sistema no da aleatoriedad.
    pub fn generated() -> Result<Self, RoundError> {
        let mut seed = Zeroizing::new([0; 16]);
        getrandom::fill(seed.as_mut()).map_err(unexpected)?;
        Ok(Self(seed))
    }

    /// La clave tal como va en el enlace, en base64url; nada si no lo es.
    pub fn from_text(text: &str) -> Option<Self> {
        let seed = Zeroizing::new(URL_SAFE_NO_PAD.decode(text).ok()?);
        Some(Self(Zeroizing::new(seed.as_slice().try_into().ok()?)))
    }

    /// El contenido cifrado con la clave.
    pub fn encrypt(&self, content: &[u8]) -> Result<Vec<u8>, RoundError> {
        age::encrypt(&self.identity()?.to_public(), content).map_err(unexpected)
    }

    /// El contenido descifrado, o nada si no se cifró con esta clave.
    pub fn decrypt(&self, content: &[u8]) -> Option<Vec<u8>> {
        age::decrypt(&self.identity().ok()?, content).ok()
    }

    fn identity(&self) -> Result<Identity, RoundError> {
        let derived = self.derived().map_err(unexpected)?;
        let prefix = Hrp::parse("age-secret-key-pq-").map_err(unexpected)?;
        let written =
            Zeroizing::new(bech32::encode::<Bech32>(prefix, &derived).map_err(unexpected)?);
        Identity::from_str(&Zeroizing::new(written.to_uppercase())).map_err(unexpected)
    }

    fn derived(&self) -> Result<Zeroizing<Vec<u8>>, openssl::error::ErrorStack> {
        let derivation = PKey::hmac(DERIVATION)?;
        let mut hmac = Signer::new(MessageDigest::sha256(), &derivation)?;
        hmac.update(self.0.as_ref())?;
        Ok(Zeroizing::new(hmac.sign_to_vec()?))
    }
}

fn unexpected(error: impl fmt::Display) -> RoundError {
    RoundError::new(Situation::Unexpected, error.to_string())
}

impl fmt::Debug for RoundKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RoundKey(…)")
    }
}

/// El enlace de la ronda, `rfirma://ronda/<id>#<clave>`; su `Debug` no lo enseña.
#[derive(Clone, PartialEq, Eq)]
pub struct RoundLink {
    /// El identificador de la invitación en Drive.
    pub invitation: String,
    /// La clave que la abre.
    pub key: RoundKey,
}

impl RoundLink {
    /// Lo que lo nombra sin decirlo: siempre lo mismo para el mismo enlace, y no lleva a él.
    pub fn fingerprint(&self) -> String {
        sha256_of(self.to_string().as_bytes())
    }
}

impl fmt::Display for RoundLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = URL_SAFE_NO_PAD.encode(self.key.0.as_ref());
        write!(f, "rfirma://ronda/{}#{key}", self.invitation)
    }
}

impl fmt::Debug for RoundLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RoundLink(…)")
    }
}

#[cfg(test)]
mod tests;
