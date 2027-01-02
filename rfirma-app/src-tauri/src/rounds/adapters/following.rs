//! La consulta de las rondas en la aplicación: el hilo que la repite, su intervalo y los eventos con los que la ventana principal sabe cuándo empieza, cómo ha ido y qué ha cambiado.

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter as _, Manager as _};

use super::versions::BridgeVersions;
use super::views::{checked_rounds, RoundNewsView};
use crate::rounds::application::following::{CheckMoment, RoundsCheck};
use crate::rounds::{keep_checking, RoundsRoot};
use crate::signing::SigningRoot;

/// Nombre del evento con el que sale la lista cuando una ronda cambia, con quién ha firmado en las que organiza la persona y las recién completadas.
pub const ROUNDS_CHANGED: &str = "rounds-changed";

/// Nombre del evento que sale al empezar una consulta, sin nada dentro.
pub const ROUNDS_CHECKING: &str = "rounds-checking";

/// Nombre del evento con el que sale cómo ha ido cada ronda al acabar una consulta, haya cambios o no.
pub const ROUNDS_CHECKED: &str = "rounds-checked";

/// Cada cuánto se consultan.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// Arranca en su propio hilo la consulta periódica para la ventana principal; la primera la pide ella.
pub fn follow_the_rounds_for_the_main_window(app: &tauri::AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        keep_checking(
            || {
                check_for_the_main_window(&app);
            },
            || {
                std::thread::sleep(EVERY);
                true
            },
        );
    });
}

/// Consulta las rondas, o se une a la consulta en marcha, y se lo cuenta a la ventana principal.
pub(super) fn check_for_the_main_window(app: &tauri::AppHandle) -> Arc<RoundsCheck> {
    let signing = app.state::<SigningRoot>();
    let versions = BridgeVersions(&signing.isolate);
    app.state::<RoundsRoot>().check(&versions, &|moment| {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        match moment {
            CheckMoment::Started => {
                let _ = window.emit(ROUNDS_CHECKING, ());
            }
            CheckMoment::Finished(check) => {
                if let Some(news) = &check.news {
                    let _ = window.emit(ROUNDS_CHANGED, RoundNewsView::from(news.clone()));
                }
                let _ = window.emit(ROUNDS_CHECKED, checked_rounds(check));
            }
        }
    })
}
