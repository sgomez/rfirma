//! El servidor de autorización de Google por HTTP y el cliente que lleva esta compilación.

use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use reqwest::StatusCode;
use serde_json::Value;

use super::drive::outside_the_runtime;
use super::refusals::{unintelligible, unreachable};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::GoogleClient;
use crate::rounds::ports::{GoogleAuthorization, Grant};

const TIMEOUT: Duration = Duration::from_secs(30);

/// Lo que contesta Google cuando la sesión caducó, se revocó o era de otro cliente.
const NO_LONGER_VALID: [&str; 2] = ["invalid_grant", "unauthorized_client"];

/// El cliente de rFirma, que solo llevan las versiones publicadas.
pub fn client_of_this_build() -> Option<GoogleClient> {
    GoogleClient::with(
        option_env!("RFIRMA_GOOGLE_CLIENT_ID")?,
        option_env!("RFIRMA_GOOGLE_CLIENT_SECRET")?,
    )
}

/// Dónde está el servidor de autorización.
#[derive(Clone, Debug)]
pub struct GoogleService {
    /// La página en la que la persona acepta.
    pub page: String,
    /// Donde se piden los *tokens*.
    pub token: String,
    /// Donde se revocan.
    pub revocation: String,
}

/// Una respuesta: su código y su cuerpo.
struct Answer {
    status: StatusCode,
    body: Value,
}

impl Answer {
    fn error(&self) -> &str {
        self.body["error"].as_str().unwrap_or_default()
    }

    fn refused(&self, what: &str) -> RoundError {
        let situation = if self.status.is_server_error() {
            Situation::Unreachable
        } else {
            Situation::Refused
        };
        RoundError::new(situation, format!("{what}: {}", self.status))
    }

    fn grant(&self, what: &str) -> Result<Grant, RoundError> {
        if !self.status.is_success() {
            return Err(self.refused(what));
        }
        let text = |name: &str| self.body[name].as_str();
        Ok(Grant {
            access: AccessToken::new(text("access_token").ok_or_else(|| unintelligible(what))?),
            lasts: Duration::from_secs(self.body["expires_in"].as_u64().unwrap_or_default()),
            refresh: text("refresh_token").map(ProtectedSecret::from_str),
            scope: text("scope").unwrap_or_default().to_owned(),
        })
    }
}

impl GoogleService {
    /// El de Google.
    pub fn of_google() -> Self {
        Self {
            page: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token: "https://oauth2.googleapis.com/token".to_owned(),
            revocation: "https://oauth2.googleapis.com/revoke".to_owned(),
        }
    }

    fn post(&self, what: &str, url: &str, form: &[(&str, &str)]) -> Result<Answer, RoundError> {
        outside_the_runtime(|| {
            let response = Client::builder()
                .timeout(TIMEOUT)
                .redirect(Policy::none())
                .user_agent(concat!("rfirma/", env!("CARGO_PKG_VERSION")))
                .build()
                .and_then(|client| client.post(url).form(form).send())
                .map_err(|error| unreachable(what, error))?;
            let status = response.status();
            let body = response.bytes().map_err(|error| unreachable(what, error))?;
            Ok(Answer {
                status,
                body: serde_json::from_slice(&body).unwrap_or_default(),
            })
        })
    }
}

/// Los secretos entran como texto de Google, así que siempre son UTF-8.
fn text_of(secret: &ProtectedSecret) -> &str {
    secret.expose_secret().unwrap_or_default()
}

impl GoogleAuthorization for GoogleService {
    fn page(&self) -> &str {
        &self.page
    }

    fn redeem(
        &self,
        client: &GoogleClient,
        code: &str,
        verifier: &str,
        back: &str,
    ) -> Result<Grant, RoundError> {
        let what = "iniciar sesion en Google";
        let form = [
            ("grant_type", "authorization_code"),
            ("client_id", client.id()),
            ("client_secret", client.secret()),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", back),
        ];
        self.post(what, &self.token, &form)?.grant(what)
    }

    fn renew(&self, client: &GoogleClient, refresh: &ProtectedSecret) -> Result<Grant, RoundError> {
        let what = "renovar la sesion de Google";
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", client.id()),
            ("client_secret", client.secret()),
            ("refresh_token", text_of(refresh)),
        ];
        let answer = self.post(what, &self.token, &form)?;
        if NO_LONGER_VALID.contains(&answer.error()) {
            let detail = format!("{what}: ya no vale");
            return Err(RoundError::new(Situation::SessionNeeded, detail));
        }
        answer.grant(what)
    }

    fn revoke(&self, refresh: &ProtectedSecret) -> Result<(), RoundError> {
        let what = "revocar la sesion de Google";
        let answer = self.post(what, &self.revocation, &[("token", text_of(refresh))])?;
        if answer.status.is_success() || answer.error() == "invalid_token" {
            return Ok(());
        }
        Err(answer.refused(what))
    }
}
