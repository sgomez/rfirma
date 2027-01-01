//! Lo soltado en la ventana: un documento abre su pestaña, y varios ficheros o alguna carpeta abren la Firma en lote.

use std::path::PathBuf;

use tauri::{Emitter as _, Manager as _};

use crate::documents::adapters::views::DroppedDocumentView;
use crate::documents::application::mass_signing::Dragged;
use crate::documents::DocumentsRoot;
use crate::DOCUMENT_DROPPED;

/// Nombre del evento con el que lo soltado abre la Firma en lote; la ventana lo recoge con `add_dropped_to_mass_signing`.
pub const MASS_SIGNING_DROPPED: &str = "mass-signing-dropped";

/// Nombre del evento con el que la ventana sabe qué abriría lo que se arrastra encima: `one` o `several`.
pub const DRAG_ENTERED: &str = "document-drag-entered";

/// Nombre del evento con el que lo arrastrado sale de la ventana o se suelta en ella.
pub const DRAG_LEFT: &str = "document-drag-left";

/// Le cuenta a la ventana qué abriría lo que entra arrastrando.
pub fn told_what_is_dragged(window: &tauri::Window, paths: &[PathBuf]) {
    let documents = window.state::<DocumentsRoot>();
    let Some(dragged) = documents.what_dragging_would_open(paths) else {
        return;
    };
    let kind = match dragged {
        Dragged::One => "one",
        Dragged::Several => "several",
    };
    let _ = window.emit(DRAG_ENTERED, kind);
}

/// Le cuenta a la ventana que lo arrastrado ya no está encima.
pub fn told_the_drag_ended(window: &tauri::Window) {
    let _ = window.emit(DRAG_LEFT, ());
}

/// Le cuenta a la ventana lo que se ha soltado en ella.
pub fn told_to_the_window(window: &tauri::Window, paths: &[PathBuf]) {
    told_the_drag_ended(window);
    let documents = window.state::<DocumentsRoot>();
    if documents.held_for_mass_signing(paths) {
        let _ = window.emit(MASS_SIGNING_DROPPED, ());
        return;
    }
    if let Some(dropped) = documents.what_was_dropped(paths) {
        let _ = window.emit(DOCUMENT_DROPPED, DroppedDocumentView::from(dropped));
    }
}

/// Le cuenta a la ventana cada paso del arrastre: lo que entra, que sale o lo que se suelta.
pub fn told_about(window: &tauri::Window, drag: &tauri::DragDropEvent) {
    match drag {
        tauri::DragDropEvent::Enter { paths, .. } => told_what_is_dragged(window, paths),
        tauri::DragDropEvent::Leave => told_the_drag_ended(window),
        tauri::DragDropEvent::Drop { paths, .. } => told_to_the_window(window, paths),
        _ => {}
    }
}
