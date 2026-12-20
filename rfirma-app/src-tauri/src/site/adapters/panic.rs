//! El pánico de una orden de la ventana de sede: rechaza la llamada como cualquier orden y cierra el trámite con el código de su fase.

use crate::crossing::Failure;
use crate::site::application::errand::LiveErrand;

/// La respuesta de la orden, o el fallo interno si entra en pánico, con el trámite cerrado ante la sede.
pub fn unless_it_panics<T>(
    live: &LiveErrand,
    command: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::crossing::panic::unless_it_panics_then(command, || {
        crate::site::application::errand::broke_down(live);
    })
}

/// Lo mismo, con el trámite de la aplicación.
pub fn unless_it_panics_in<T>(
    app: &tauri::AppHandle,
    command: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    use tauri::Manager as _;

    unless_it_panics(&app.state::<crate::site::SiteRoot>().errand, command)
}
