//! Lo soltado en la ventana: un documento abre su pestaña, y varios ficheros o alguna carpeta abren la Firma masiva.

use std::path::PathBuf;

use tauri::{Emitter as _, Manager as _};

use crate::documents::adapters::views::DroppedDocumentView;
use crate::documents::DocumentsRoot;
use crate::DOCUMENT_DROPPED;

/// Nombre del evento con el que lo soltado abre la Firma masiva; la ventana lo recoge con `add_dropped_to_mass_signing`.
pub const MASS_SIGNING_DROPPED: &str = "mass-signing-dropped";

/// Le cuenta a la ventana lo que se ha soltado en ella.
pub fn told_to_the_window(window: &tauri::Window, paths: &[PathBuf]) {
    let documents = window.state::<DocumentsRoot>();
    if documents.held_for_mass_signing(paths) {
        let _ = window.emit(MASS_SIGNING_DROPPED, ());
        return;
    }
    if let Some(dropped) = documents.what_was_dropped(paths) {
        let _ = window.emit(DOCUMENT_DROPPED, DroppedDocumentView::from(dropped));
    }
}
