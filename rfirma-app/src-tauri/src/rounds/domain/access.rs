//! El acceso al Drive de quien organiza, sin saber cómo se ha conseguido.

use std::fmt;

/// El *token* de acceso a Drive; su `Debug` no lo enseña.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    /// El que acaba de dar la sesión de Google.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// El valor, para la cabecera de la petición.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken(…)")
    }
}
