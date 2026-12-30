//! El acceso a Drive de una compilación que todavía no sabe iniciar sesión en Google.

use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::ports::DriveAccess;

/// Nadie ha iniciado sesión.
pub struct NoGoogleSession;

impl DriveAccess for NoGoogleSession {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        Err(RoundError::new(
            Situation::SessionNeeded,
            "no hay sesion de Google",
        ))
    }
}
