//! Las órdenes de documentos: abrir por el portal, leer, recientes, rúbrica, destino y abrir el PDF firmado o su carpeta.

use tauri::{Emitter as _, State};

use crate::documents::adapters::dropping::MASS_SIGNING_DROPPED;
use crate::documents::application::mass_signing::{chosen_to_open, ToOpen};

use crate::documents::DocumentsRoot;
use crate::signing::SigningRoot;

use super::tauri_rubric::{RubricChoiceView, RubricView};
use super::views::{
    DestinationView, OpenedDocumentView, RecentDocumentView, SingleDestinationView,
};
use crate::crossing::Failure;
use crate::documents::domain::rubric::{RubricError, Situation};
use crate::signing::adapters::views::PlacementView;
use crate::signing::domain::VisibleBox;

/// Abre el diálogo del sistema y apunta lo que el portal conceda.
#[tauri::command(async)]
pub fn open_document(
    app_handle: tauri::AppHandle,
    documents: State<'_, DocumentsRoot>,
) -> Result<Option<OpenedDocumentView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let chosen = chosen_to_open(documents.portal.as_ref(), &dialog_clues(&documents))
            .map_err(|error| Failure::new("documentUnreadable", error))?;
        Ok(opened_or_held(&app_handle, &documents, chosen))
    })
}

fn opened_or_held(
    app_handle: &tauri::AppHandle,
    documents: &DocumentsRoot,
    chosen: ToOpen,
) -> Option<OpenedDocumentView> {
    match chosen {
        ToOpen::Nothing => None,
        ToOpen::One(handle) => Some(
            crate::documents::application::documents::note_opened(
                documents.memory.as_ref(),
                documents.files.as_ref(),
                &documents.opened,
                handle,
            )
            .into(),
        ),
        ToOpen::Several(paths) => {
            documents.held_for_mass_signing(&paths);
            let _ = app_handle.emit(MASS_SIGNING_DROPPED, ());
            None
        }
    }
}

fn dialog_clues(documents: &DocumentsRoot) -> crate::documents::ports::DialogClues {
    let clues = crate::documents::ports::DialogClues::new().with_filter("PDF", &["pdf"]);
    match crate::documents::application::documents::starting_folder(
        documents.memory.as_ref(),
        documents.files.as_ref(),
        &documents.chosen_folder(),
    ) {
        Some(folder) => clues.with_starting_folder(folder),
        None => clues,
    }
}

/// Los bytes del documento abierto.
#[tauri::command(async)]
pub fn read_document(
    id: String,
    documents: State<'_, DocumentsRoot>,
    app_handle: tauri::AppHandle,
) -> Result<tauri::ipc::Response, Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        Ok(tauri::ipc::Response::new(
            crate::documents::application::documents::bytes_of(
                documents.files.as_ref(),
                &documents.opened,
                &id,
            )?,
        ))
    })
}

/// **Orden 11.** La bandeja entera, la más reciente primero.
///
/// Bandeja de documentos recientes (ADR-0010).
#[tauri::command(async)]
pub fn list_recents(
    documents: State<'_, DocumentsRoot>,
) -> Result<Vec<RecentDocumentView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(crate::documents::application::recents::listed_rows(
            documents.memory.as_ref(),
            documents.files.as_ref(),
            &documents.opened,
        )
        .into_iter()
        .map(RecentDocumentView::from)
        .collect())
    })
}

/// Anota en la bandeja el documento abierto y su recuadro.
#[tauri::command(async)]
pub fn record_recent(
    id: String,
    placement: Option<PlacementView>,
    documents: State<'_, DocumentsRoot>,
) -> Result<RecentDocumentView, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(crate::documents::application::recents::take(
            documents.memory.as_ref(),
            documents.files.as_ref(),
            &documents.opened,
            &id,
            placement.map(VisibleBox::from),
        )?
        .into())
    })
}

/// Quita una fila de la bandeja de recientes.
#[tauri::command(async)]
pub fn forget_recent(id: String, documents: State<'_, DocumentsRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(crate::documents::application::recents::forget(
            documents.memory.as_ref(),
            documents.files.as_ref(),
            &documents.opened,
            &id,
        )?)
    })
}

/// Abre el diálogo del portal y adopta la imagen elegida como rúbrica (ADR-0012).
#[tauri::command(async)]
pub fn choose_rubric(
    documents: State<'_, DocumentsRoot>,
) -> Result<Option<RubricChoiceView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let clues = crate::documents::ports::DialogClues::new()
            .with_filter("Imagen", &["png", "jpg", "jpeg"]);
        let Some(chosen) = documents
            .portal
            .pick_file(&clues)
            .map_err(|error| RubricError::new(Situation::SourceUnreadable, error))
            .transpose()
        else {
            return Ok(None);
        };
        let adopted = chosen.and_then(|path| documents.rubric.adopt(&path));
        Ok(Some(match adopted {
            Ok(normalized) => RubricChoiceView::adopted(&normalized),
            Err(error) => RubricChoiceView::refused(&error),
        }))
    })
}

/// La rúbrica adoptada si la hay (ADR-0012).
#[tauri::command(async)]
pub fn read_rubric(documents: State<'_, DocumentsRoot>) -> Result<Option<RubricView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let stored = documents.rubric.stored()?;
        Ok(stored.map(|bytes| RubricView::from_bytes(&bytes)))
    })
}

/// Destino previsto para el documento antes de firmar: el de esta firma si se eligió uno.
#[tauri::command(async)]
pub fn preview_destination(
    id: String,
    destination: Option<String>,
    documents: State<'_, DocumentsRoot>,
) -> Result<DestinationView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let document = documents.opened_document(&id)?;
        Ok(documents
            .where_it_lands(&document, destination.as_deref())?
            .into())
    })
}

/// Abre el diálogo de guardar y apunta el destino de una sola firma (ADR-0011).
#[tauri::command(async)]
pub fn choose_single_destination(
    id: String,
    documents: State<'_, DocumentsRoot>,
) -> Result<Option<SingleDestinationView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let document = documents.opened_document(&id)?;
        let chosen = documents
            .choose_single_destination(&document)
            .map_err(|error| Failure::new("folderUnwritable", error))?;
        Ok(chosen.map(SingleDestinationView::from))
    })
}

/// Abre el selector de directorio y guarda la carpeta de destino elegida (ADR-0011).
#[tauri::command(async)]
pub fn choose_destination(
    app_handle: tauri::AppHandle,
    signing: State<'_, SigningRoot>,
) -> Result<Option<String>, Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_dialog::DialogExt;

        let Some(chosen) = app_handle.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let folder = chosen
            .into_path()
            .map_err(|error| Failure::new("folderMissing", error.to_string()))?;
        let (next, name) = crate::signing::application::configuration::with_destination(
            &signing.configuration(),
            crate::documents::domain::destination::DestinationFolder::at(folder),
        );
        signing.memory.remember_configuration(&next)?;
        Ok(Some(name))
    })
}

/// Abre el PDF firmado con el visor del sistema (ADR-0011).
#[tauri::command(async)]
pub fn open_signed_document(
    app_handle: tauri::AppHandle,
    signing: State<'_, SigningRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let landing = signing.signed_document()?;
        app_handle
            .opener()
            .open_path(landing.to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}

/// Abre con el visor del sistema el documento abierto tras el asa (ADR-0011).
#[tauri::command(async)]
pub fn open_opened_document(
    document: String,
    app_handle: tauri::AppHandle,
    documents: State<'_, DocumentsRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let document = documents.opened_document(&document)?;
        app_handle
            .opener()
            .open_path(document.reading_path().to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}

/// Abre la carpeta del documento abierto tras el asa (ADR-0011).
#[tauri::command(async)]
pub fn open_opened_folder(
    document: String,
    app_handle: tauri::AppHandle,
    documents: State<'_, DocumentsRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let document = documents.opened_document(&document)?;
        let folder = document
            .reading_path()
            .parent()
            .ok_or_else(|| Failure::new("folderMissing", document.name().to_string()))?;
        app_handle
            .opener()
            .open_path(folder.to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}

/// Abre la carpeta donde quedó el PDF firmado (ADR-0011).
#[tauri::command(async)]
pub fn open_signed_folder(
    app_handle: tauri::AppHandle,
    signing: State<'_, SigningRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let folder = signing.signed_folder()?;
        app_handle
            .opener()
            .open_path(folder.to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}
