//! El cliente HTTP de la TSA, sobre `reqwest::blocking`: manda la petición y trae la respuesta sin leerla (ADR-0030).

use std::error::Error;
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use tokio::runtime::{Handle, RuntimeFlavor};

use crate::signing::domain::tsa::Tsa;
use crate::signing::ports::TimestampAuthority;

const TIMESTAMP_QUERY: &str = "application/timestamp-query";

/// De conectar a tener la respuesta entera.
#[cfg(not(test))]
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

/// Corto en las pruebas, para que la que espera a que se pase no tarde lo que el de verdad.
#[cfg(test)]
const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

/// La TSA de producción, con la validación TLS del sistema.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpTimestampAuthority;

impl TimestampAuthority for HttpTimestampAuthority {
    fn answer(&self, tsa: &Tsa, request: &[u8]) -> Result<Vec<u8>, String> {
        without_holding_the_runtime(|| posted(tsa, request))
    }
}

fn posted(tsa: &Tsa, request: &[u8]) -> Result<Vec<u8>, String> {
    let mut post = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(ANSWER_TIMEOUT)
        .build()
        .map_err(unanswered)?
        .post(tsa.url().clone())
        .header(CONTENT_TYPE, TIMESTAMP_QUERY)
        .body(request.to_vec());
    if let Some((user, password)) = tsa.login() {
        post = post.basic_auth(user, Some(password));
    }
    let response = post.send().map_err(unanswered)?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("responde {status}"));
    }
    response
        .bytes()
        .map(|bytes| bytes.to_vec())
        .map_err(unanswered)
}

/// El fallo de `reqwest` y su causa primera, sin la URL, que lleva las credenciales.
fn unanswered(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return format!("no contesta en {} segundos", ANSWER_TIMEOUT.as_secs());
    }
    let error = error.without_url();
    let mut cause: &dyn Error = &error;
    while let Some(deeper) = cause.source() {
        cause = deeper;
    }
    format!("{error}: {cause}")
}

/// Corre `action` en un hilo aparte, porque `reqwest::blocking` revienta dentro de tokio, y cede el sitio a las demás tareas mientras espera.
fn without_holding_the_runtime<T: Send>(action: impl FnOnce() -> T + Send) -> T {
    let waiting = || {
        std::thread::scope(|scope| {
            scope
                .spawn(action)
                .join()
                .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
        })
    };
    match Handle::try_current().map(|runtime| runtime.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(waiting),
        _ => waiting(),
    }
}

#[cfg(test)]
mod tests;
