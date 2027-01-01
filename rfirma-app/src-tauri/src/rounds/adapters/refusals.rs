//! Qué dice una respuesta de Google que no trae lo pedido: que vuelva más tarde, que lo rechaza, que no se entiende o que enseña una página.

use reqwest::blocking::Response;
use reqwest::header::CONTENT_TYPE;
use reqwest::StatusCode;

use crate::rounds::domain::error::{RoundError, Situation};

/// Un exceso de peticiones de Drive llega como 429 o como un 403 con ese motivo dentro.
pub(super) fn asks_to_come_back_later(response: Response) -> bool {
    let status = response.status();
    status == StatusCode::TOO_MANY_REQUESTS
        || status.is_server_error()
        || (status == StatusCode::FORBIDDEN
            && response
                .text()
                .is_ok_and(|body| body.contains("ateLimitExceeded")))
}

pub(super) fn rejected(what: &str, status: StatusCode) -> RoundError {
    let situation = match status {
        StatusCode::UNAUTHORIZED => Situation::SessionNeeded,
        _ => Situation::Refused,
    };
    RoundError::new(situation, format!("{what}: {status}"))
}

/// El error de `reqwest` sin la URL, que lleva identificadores de la ronda.
pub(super) fn unreachable(what: &str, error: reqwest::Error) -> RoundError {
    RoundError::new(
        Situation::Unreachable,
        format!("{what}: {}", error.without_url()),
    )
}

pub(super) fn unintelligible(what: &str) -> RoundError {
    RoundError::new(
        Situation::Refused,
        format!("{what}: la respuesta no se entiende"),
    )
}

/// En vez del fichero, la página de inicio de sesión o la de aviso.
pub(super) fn is_a_page(response: &Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.starts_with("text/html"))
}
