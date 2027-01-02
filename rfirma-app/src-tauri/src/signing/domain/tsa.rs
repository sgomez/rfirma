//! `Tsa`, la TSA que pide la sede y con qué se entra en ella; ni su nombre ni su `Debug` dicen las credenciales (ADR-0030).

use std::fmt;

use url::Url;

/// Una TSA a la que se puede llamar por `http` o `https`.
#[derive(Clone, PartialEq, Eq)]
pub struct Tsa {
    url: Url,
    login: Option<(String, String)>,
}

impl Tsa {
    /// La de esa URL, si se puede usar; el usuario y la contraseña de `login` mandan sobre los de la URL.
    pub fn at(url: &str, login: Option<(&str, &str)>) -> Option<Self> {
        let mut url = Url::parse(url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))?;
        if login.is_some() {
            url.set_username("").ok()?;
            url.set_password(None).ok()?;
        }
        Some(Self {
            url,
            login: login.map(|(user, password)| (user.to_owned(), password.to_owned())),
        })
    }

    /// A dónde se manda la petición, con las credenciales que traiga la URL: para llamar, no para enseñar.
    pub fn url(&self) -> &Url {
        &self.url
    }

    /// El usuario y la contraseña de la autenticación básica, si la sede los da aparte.
    pub fn login(&self) -> Option<(&str, &str)> {
        self.login
            .as_ref()
            .map(|(user, password)| (user.as_str(), password.as_str()))
    }
}

/// Solo el esquema, el servidor y el puerto: la ruta y los parámetros pueden llevar una clave.
impl fmt::Display for Tsa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.url.origin().ascii_serialization())
    }
}

impl fmt::Debug for Tsa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tsa({self})")
    }
}

#[cfg(test)]
mod tests;
