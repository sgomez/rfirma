//! La lista de la Firma en lote del escritorio: lo que entra por los dos diálogos o soltado, sin repetir y contando lo que no es PDF, su fase y dónde cae cada firmado (ADR-0011).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::documents::application::documents::{self as opening, checked, OpenedDocuments};
use crate::documents::domain::destination::{
    CheckedFolder, DestinationFolder, DestinationMode, FolderFact,
};
use crate::documents::domain::document::{is_a_portal_grant, Document};
use crate::documents::domain::error::DocumentError;
use crate::documents::domain::mass_signing::{
    DocumentFailure, Inspection, MassEntry, MassSigning, MassSigningReport,
};
use crate::documents::ports::{DialogClues, DocumentFiles, DocumentsMemory, PortalDialogs};
use crate::site::domain::protocol::{shape_of, DetectedShape};

const UNREADABLE: &str = "documentUnreadable";

/// En qué punto está la Firma en lote: revisando la lista, firmando o enseñando el resultado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MassPhase {
    #[default]
    Reviewing,
    Signing,
    Finished,
}

/// Por qué la lista no admite lo que se le pide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MassListError {
    /// La Firma en lote ya ha empezado: no entra nada hasta «Firmar otros documentos».
    Busy,
    /// No hay ningún documento que firmar.
    Empty,
    /// El diálogo del sistema ha fallado.
    Dialog(String),
}

/// La lista tal como está: sus documentos en orden, cuántos ficheros se saltaron por no ser PDF, su fase y la carpeta de salida elegida para ella.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub entries: Vec<MassEntry>,
    pub skipped: usize,
    pub phase: MassPhase,
    /// La carpeta de salida de esta Firma en lote; sin ella manda la preferencia.
    pub destination: Option<PathBuf>,
}

/// La única lista de la Firma en lote de esta sesión.
#[derive(Default)]
pub struct MassSigningList(Mutex<ListState>);

#[derive(Default)]
struct ListState {
    listed: Listed,
    known: HashSet<PathBuf>,
    left_unsigned: HashSet<PathBuf>,
    first_signed: Option<PathBuf>,
    /// Lo que sacó la carpeta de salida actual: no vuelve a entrar hasta que se elija otra.
    left_out: HashSet<PathBuf>,
}

/// Lo que la persona eligió con el diálogo de ficheros, añadido a la lista; nada si cerró el diálogo.
pub fn chosen_files(
    portal: &dyn PortalDialogs,
    files: &dyn DocumentFiles,
    opened: &OpenedDocuments,
    list: &MassSigningList,
    inspect: &dyn Fn(&[u8]) -> Inspection,
) -> Result<Option<Listed>, MassListError> {
    refused_once_begun(list)?;
    let chosen = portal
        .pick_files(&DialogClues::new().with_filter("PDF", &["pdf"]))
        .map_err(MassListError::Dialog)?;
    if chosen.is_empty() {
        return Ok(None);
    }
    dropped(files, opened, list, &chosen, inspect).map(Some)
}

/// Lo que la persona eligió con el diálogo de carpetas, añadido a la lista; nada si cerró el diálogo.
pub fn chosen_folder(
    portal: &dyn PortalDialogs,
    files: &dyn DocumentFiles,
    opened: &OpenedDocuments,
    list: &MassSigningList,
    inspect: &dyn Fn(&[u8]) -> Inspection,
) -> Result<Option<Listed>, MassListError> {
    refused_once_begun(list)?;
    let Some(folder) = portal
        .pick_folder(&DialogClues::new())
        .map_err(MassListError::Dialog)?
    else {
        return Ok(None);
    };
    dropped(files, opened, list, &[folder], inspect).map(Some)
}

/// Los ficheros y carpetas soltados, añadidos a la lista.
pub fn dropped(
    files: &dyn DocumentFiles,
    opened: &OpenedDocuments,
    list: &MassSigningList,
    paths: &[PathBuf],
    inspect: &dyn Fn(&[u8]) -> Inspection,
) -> Result<Listed, MassListError> {
    let mut state = crate::lock(&list.0);
    let ListState { listed, known, .. } = &mut *state;
    if listed.phase != MassPhase::Reviewing {
        return Err(MassListError::Busy);
    }
    let outside_the_destination = |path: &Path, inside: Option<&(String, PathBuf)>| {
        listed.destination.as_deref().is_none_or(|destination| {
            !falls_inside_the_destination(files, path, inside, destination)
        })
    };
    let candidates: Vec<_> = paths
        .iter()
        .flat_map(|path| candidates_of(files, path))
        .filter(|(path, inside)| outside_the_destination(path, inside.as_ref()))
        .collect();
    for (path, inside) in candidates {
        let canonical = files.canonical(&path).unwrap_or_else(|| path.clone());
        if !known.insert(canonical) {
            continue;
        }
        let inspection = match files.read(&path) {
            Ok(bytes) if shape_of(&bytes) != DetectedShape::Pdf => {
                listed.skipped += 1;
                continue;
            }
            Ok(bytes) => inspect(&bytes),
            Err(detail) => Inspection::Rejected(DocumentFailure {
                situation: UNREADABLE.to_owned(),
                detail,
            }),
        };
        listed.entries.push(MassEntry {
            id: opened.mint(Document::passing_through(path.clone())),
            input: path,
            inside,
            included: inspection.is_admitted(),
            inspection,
        });
    }
    Ok(listed.clone())
}

fn candidates_of(
    files: &dyn DocumentFiles,
    path: &Path,
) -> Vec<(PathBuf, Option<(String, PathBuf)>)> {
    if files.folder_fact(path) != FolderFact::Folder {
        return vec![(path.to_path_buf(), None)];
    }
    let entered = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    files
        .files_under(path)
        .into_iter()
        .map(|file| {
            let relative = file.strip_prefix(path).unwrap_or(&file).to_path_buf();
            (file, Some((entered.clone(), relative)))
        })
        .collect()
}

fn refused_once_begun(list: &MassSigningList) -> Result<(), MassListError> {
    match crate::lock(&list.0).listed.phase {
        MassPhase::Reviewing => Ok(()),
        _ => Err(MassListError::Busy),
    }
}

/// La carpeta de salida de esta Firma en lote, elegida con el selector de carpeta sin tocar la preferencia; nada si se cerró (ADR-0011).
pub fn chosen_destination(
    portal: &dyn PortalDialogs,
    files: &dyn DocumentFiles,
    list: &MassSigningList,
) -> Result<Option<Listed>, MassListError> {
    refused_once_begun(list)?;
    let Some(folder) = portal
        .pick_folder(&DialogClues::new())
        .map_err(MassListError::Dialog)?
    else {
        return Ok(None);
    };
    let mut state = crate::lock(&list.0);
    let ListState {
        listed,
        known,
        left_out,
        ..
    } = &mut *state;
    for released in left_out.drain() {
        known.remove(&released);
    }
    listed.entries.retain(|entry| {
        let kept =
            !falls_inside_the_destination(files, &entry.input, entry.inside.as_ref(), &folder);
        if !kept {
            left_out.insert(
                files
                    .canonical(&entry.input)
                    .unwrap_or_else(|| entry.input.clone()),
            );
        }
        kept
    });
    listed.destination = Some(folder);
    Ok(Some(listed.clone()))
}

fn falls_inside_the_destination(
    files: &dyn DocumentFiles,
    path: &Path,
    inside: Option<&(String, PathBuf)>,
    destination: &Path,
) -> bool {
    let canonical = |path: &Path| files.canonical(path).unwrap_or_else(|| path.to_path_buf());
    let Some(entered) = folder_that_entered(path, inside) else {
        return false;
    };
    let (entered, destination) = (canonical(entered), canonical(destination));
    destination != entered
        && destination.starts_with(&entered)
        && canonical(path).starts_with(&destination)
}

fn folder_that_entered<'a>(path: &'a Path, inside: Option<&(String, PathBuf)>) -> Option<&'a Path> {
    let (_, relative) = inside?;
    path.ancestors().nth(relative.components().count())
}

/// Si lo soltado abre la Firma en lote: varios ficheros o alguna carpeta; un solo fichero abre su pestaña.
pub fn is_for_mass_signing(files: &dyn DocumentFiles, paths: &[PathBuf]) -> bool {
    paths.len() > 1
        || paths
            .iter()
            .any(|path| files.folder_fact(path) == FolderFact::Folder)
}

/// Qué entraría de lo que se arrastra encima de la ventana.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dragged {
    One,
    Several,
}

/// Qué abriría soltar estas rutas; nada si no hay ninguna.
pub fn dragged(files: &dyn DocumentFiles, paths: &[PathBuf]) -> Option<Dragged> {
    if paths.is_empty() {
        None
    } else if is_for_mass_signing(files, paths) {
        Some(Dragged::Several)
    } else {
        Some(Dragged::One)
    }
}

/// Lo que eligió la persona en el diálogo de abrir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToOpen {
    Nothing,
    One(PathBuf),
    Several(Vec<PathBuf>),
}

/// Abre el diálogo de abrir con selección múltiple: uno abre su pestaña, varios van a la Firma en lote.
pub fn chosen_to_open(portal: &dyn PortalDialogs, clues: &DialogClues) -> Result<ToOpen, String> {
    let mut chosen = portal.pick_files(clues)?;
    Ok(match chosen.len() {
        0 => ToOpen::Nothing,
        1 => ToOpen::One(chosen.remove(0)),
        _ => ToOpen::Several(chosen),
    })
}

/// Marca o desmarca esos documentos mientras se revisa la lista; uno rechazado nunca se marca.
pub fn marked(
    list: &MassSigningList,
    ids: &[String],
    included: bool,
) -> Result<Listed, MassListError> {
    let mut state = crate::lock(&list.0);
    let listed = &mut state.listed;
    if listed.phase != MassPhase::Reviewing {
        return Err(MassListError::Busy);
    }
    for entry in listed
        .entries
        .iter_mut()
        .filter(|entry| ids.contains(&entry.id))
    {
        entry.included = included && entry.inspection.is_admitted();
    }
    Ok(listed.clone())
}

/// La lista tal como está.
pub fn listed_now(list: &MassSigningList) -> Listed {
    crate::lock(&list.0).listed.clone()
}

/// Cierra la lista y pasa a firmar, si tiene algún documento marcado.
pub fn begun(list: &MassSigningList) -> Result<Listed, MassListError> {
    let mut state = crate::lock(&list.0);
    let listed = &mut state.listed;
    if listed.phase != MassPhase::Reviewing {
        return Err(MassListError::Busy);
    }
    if !listed.entries.iter().any(|entry| entry.included) {
        return Err(MassListError::Empty);
    }
    listed.phase = MassPhase::Signing;
    Ok(listed.clone())
}

/// La Firma en lote ha terminado y enseña su resultado, del que recuerda lo que quedó sin firmar.
pub fn finished(list: &MassSigningList, report: &MassSigningReport) {
    let mut state = crate::lock(&list.0);
    state.listed.phase = MassPhase::Finished;
    state.left_unsigned = report
        .outcomes
        .iter()
        .filter(|outcome| outcome.result.is_err())
        .map(|outcome| outcome.input.clone())
        .collect();
    let signed_now = report
        .outcomes
        .iter()
        .find(|outcome| outcome.result.is_ok())
        .map(|outcome| outcome.input.clone());
    state.first_signed = signed_now.or(state.first_signed.take());
}

/// Vuelve a revisar la misma lista con solo lo que quedó sin firmar marcado, también tras «Detener».
pub fn retried(list: &MassSigningList) -> Result<Listed, MassListError> {
    let mut state = crate::lock(&list.0);
    let ListState {
        listed,
        left_unsigned,
        ..
    } = &mut *state;
    match listed.phase {
        MassPhase::Signing => return Err(MassListError::Busy),
        MassPhase::Reviewing => return Ok(listed.clone()),
        MassPhase::Finished => {}
    }
    for entry in &mut listed.entries {
        entry.included = entry.inspection.is_admitted() && left_unsigned.contains(&entry.input);
    }
    listed.phase = MassPhase::Reviewing;
    Ok(listed.clone())
}

/// Vuelve a revisar la misma lista, cuando la firma no llegó a empezar.
pub fn reopened(list: &MassSigningList) {
    crate::lock(&list.0).listed.phase = MassPhase::Reviewing;
}

/// Vacía la lista y vuelve a revisar, para firmar otros documentos.
pub fn restarted(list: &MassSigningList) {
    *crate::lock(&list.0) = ListState::default();
}

/// Cuántos documentos de la lista caerían junto a su original, según el modo de destino y si vinieron del portal (ADR-0011).
pub fn beside_the_originals(memory: &dyn DocumentsMemory, listed: &Listed) -> usize {
    if !lands_beside_the_originals(memory, listed) {
        return 0;
    }
    listed
        .entries
        .iter()
        .filter(|entry| !is_a_portal_grant(&entry.input))
        .count()
}

fn lands_beside_the_originals(memory: &dyn DocumentsMemory, listed: &Listed) -> bool {
    listed.destination.is_none() && memory.destination_mode() == DestinationMode::NextToTheOriginal
}

/// La carpeta de destino de la lista: la elegida para ella o, sin elegir, la preferencia.
pub fn destination_of(
    memory: &dyn DocumentsMemory,
    documents_folder: &Path,
    listed: &Listed,
) -> DestinationFolder {
    match &listed.destination {
        Some(chosen) => DestinationFolder::at(chosen),
        None => opening::chosen_folder(memory, documents_folder),
    }
}

/// Dónde cae cada documento marcado de la lista y la carpeta de destino, que tiene que existir antes del PIN (ADR-0011).
pub fn planned(
    memory: &dyn DocumentsMemory,
    files: &dyn DocumentFiles,
    documents_folder: &Path,
    listed: &Listed,
) -> Result<(MassSigning, CheckedFolder), DocumentError> {
    let destination = checked(files, &destination_of(memory, documents_folder, listed))?;
    let beside_the_original = lands_beside_the_originals(memory, listed);
    let documents = listed
        .entries
        .iter()
        .filter(|entry| entry.included)
        .map(|entry| entry.landing_in(destination.path(), beside_the_original))
        .collect();
    Ok((MassSigning::of(documents, listed.skipped), destination))
}

/// La carpeta que enseña los firmados: la de destino o, junto a los originales, la que entró con el primer firmado o la suya si iba suelto (ADR-0011).
pub fn folder_of_the_signed(
    memory: &dyn DocumentsMemory,
    documents_folder: &Path,
    list: &MassSigningList,
) -> DestinationFolder {
    let state = crate::lock(&list.0);
    let listed = &state.listed;
    listed
        .entries
        .iter()
        .find(|entry| state.first_signed.as_ref() == Some(&entry.input))
        .filter(|entry| {
            lands_beside_the_originals(memory, listed) && !is_a_portal_grant(&entry.input)
        })
        .and_then(|entry| {
            folder_that_entered(&entry.input, entry.inside.as_ref()).or(entry.input.parent())
        })
        .map(DestinationFolder::at)
        .unwrap_or_else(|| destination_of(memory, documents_folder, listed))
}

#[cfg(test)]
mod tests;
