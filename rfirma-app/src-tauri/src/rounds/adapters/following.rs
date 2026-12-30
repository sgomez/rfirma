//! La consulta periódica de las rondas en la aplicación: su hilo, su intervalo y el evento con el que la ventana recibe las novedades.

use std::time::Duration;

use tauri::{Emitter as _, Manager as _};

use super::versions::BridgeVersions;
use super::views::RoundNewsView;
use crate::rounds::{keep_checking, RoundsRoot};
use crate::signing::SigningRoot;

/// Nombre del evento con el que sale la lista cuando una ronda cambia, con quién ha firmado en las que organiza la persona.
pub const ROUNDS_CHANGED: &str = "rounds-changed";

/// Cada cuánto se consultan.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// Arranca en su propio hilo la consulta para la ventana principal, que empieza en el acto.
pub fn follow_the_rounds_for_the_main_window(app: &tauri::AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        keep_checking(
            || {
                let signing = app.state::<SigningRoot>();
                app.state::<RoundsRoot>()
                    .check(&BridgeVersions(&signing.isolate))
            },
            || {
                std::thread::sleep(EVERY);
                true
            },
            |news| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.emit(ROUNDS_CHANGED, RoundNewsView::from(news));
                }
            },
        );
    });
}
