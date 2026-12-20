//! El envoltorio de toda orden `async`: si entra en pánico, la llamada se rechaza con un fallo interno en vez de quedarse sin respuesta.

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use super::Failure;

thread_local! {
    static WHERE_IT_PANICKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// La respuesta de la orden, o el fallo interno si entra en pánico.
pub fn unless_it_panics<T>(command: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    unless_it_panics_then(command, || {})
}

/// Lo mismo, y antes de rechazar, `after_the_panic`: lo que la orden deja a medias y alguien espera.
pub fn unless_it_panics_then<T>(
    command: impl FnOnce() -> Result<T, Failure>,
    after_the_panic: impl FnOnce(),
) -> Result<T, Failure> {
    note_where_it_panics();
    WHERE_IT_PANICKED.with(|place| place.borrow_mut().take());
    panic::catch_unwind(AssertUnwindSafe(command)).unwrap_or_else(|_| {
        after_the_panic();
        Err(an_internal_failure())
    })
}

/// La situación de un pánico, con el fichero y la línea, nunca el mensaje: puede llevar rutas o datos de la persona (ADR-0054).
fn an_internal_failure() -> Failure {
    let place = WHERE_IT_PANICKED
        .with(|place| place.borrow_mut().take())
        .unwrap_or_else(|| "lugar desconocido".to_owned());
    Failure::new("internalFailure", format!("panico en {place}"))
}

/// Encadena al gancho que hubiera uno que apunta, en el hilo del pánico, dónde ocurrió.
fn note_where_it_panics() {
    static CHAINED: Once = Once::new();
    CHAINED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if let Some(location) = info.location() {
                let place = format!("{}:{}", location.file(), location.line());
                WHERE_IT_PANICKED.with(|noted| *noted.borrow_mut() = Some(place));
            }
            previous(info);
        }));
    });
}

#[cfg(test)]
mod tests;
