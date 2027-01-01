//! Los tipos de la Firma en lote que cruzan a la ventana —la lista revisada, el avance y el resultado—, con nombres y carpetas para enseñar y ninguna ruta (ADR-0011).

use std::path::Path;

use serde::Serialize;

use crate::crossing::{crossing, Failure};
use crate::documents::domain::document::containing_folder;
use crate::documents::domain::mass_signing::{
    DocumentFailure, DocumentOutcome, Inspection, MassEntry, MassSigningReport,
};
use crate::documents::{Listed, MassPhase};
use crate::signing::application::mass_signing::{pages_unresolved, PAGE_NOT_FOUND};
use crate::signing::domain::PageSet;

crossing! {
    /// En qué punto está la Firma en lote.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum MassSigningPhaseView {
        /// Revisando la lista antes del PIN.
        Reviewing,
        /// Firmando de uno en uno.
        Signing,
        /// Enseñando el resultado.
        Finished,
    }
}

impl From<MassPhase> for MassSigningPhaseView {
    fn from(phase: MassPhase) -> Self {
        match phase {
            MassPhase::Reviewing => Self::Reviewing,
            MassPhase::Signing => Self::Signing,
            MassPhase::Finished => Self::Finished,
        }
    }
}

crossing! {
    /// Una fila de la lista revisada: el documento y su estado antes del PIN.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningRowView {
        /// El asa del documento, con la que se lee para la plantilla.
        pub id: String,
        /// Nombre del fichero.
        pub name: String,
        /// La carpeta que entró y el camino dentro de ella, o nada si entró suelto.
        pub folder: Option<String>,
        /// Cuántas páginas tiene, si se sabe.
        pub pages: Option<u32>,
        /// Por qué sale de la lista sin firmar, si no se puede firmar.
        pub refusal: Option<Failure>,
        /// Si ya trae firmas.
        pub previous_signatures: bool,
        /// Si las páginas de la firma visible no se resuelven en él, y se firmaría sin ella.
        pub pages_unresolved: bool,
        /// Si va marcado para firmarse.
        pub included: bool,
    }
}

crossing! {
    /// Dónde cae la Firma en lote: la carpeta de destino y cuántos documentos van junto a su original.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningDestinationView {
        /// Nombre de la carpeta de destino.
        pub folder: String,
        /// Por qué no vale la carpeta de destino, si no vale; se comprueba antes del PIN.
        pub refusal: Option<Failure>,
        /// Cuántos documentos caen junto a su original y no en la carpeta de destino.
        pub beside_the_originals: usize,
        /// Si entró una carpeta, cuya estructura se reproduce en el destino.
        pub folder_entered: bool,
    }
}

impl MassSigningDestinationView {
    /// El destino con el nombre de su carpeta, por qué no vale si no vale, cuántos van junto a su original y si entró una carpeta.
    pub fn of(
        folder: &str,
        refusal: Option<Failure>,
        beside_the_originals: usize,
        listed: &Listed,
    ) -> Self {
        Self {
            folder: folder.to_owned(),
            refusal: refusal.map(|refusal| Failure::new(&refusal.situation, folder)),
            beside_the_originals,
            folder_entered: listed.entries.iter().any(|entry| entry.inside.is_some()),
        }
    }
}

crossing! {
    /// La lista de la Firma en lote tal como se revisa antes del PIN.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningListView {
        /// En qué punto está.
        pub phase: MassSigningPhaseView,
        /// Los documentos, en el orden en que se firman.
        pub documents: Vec<MassSigningRowView>,
        /// Cuántos ficheros se saltaron por no ser PDF.
        pub skipped: usize,
        /// Cuántos documentos ya traen firmas, para avisarlo una vez.
        pub with_previous_signatures: usize,
        /// Dónde cae.
        pub destination: MassSigningDestinationView,
    }
}

impl MassSigningListView {
    /// La lista con el estado de cada fila contra las páginas escritas.
    pub fn of(
        listed: &Listed,
        pages: Option<&PageSet>,
        destination: MassSigningDestinationView,
    ) -> Self {
        let documents: Vec<MassSigningRowView> = listed
            .entries
            .iter()
            .map(|entry| row_of(entry, pages))
            .collect();
        Self {
            phase: listed.phase.into(),
            with_previous_signatures: documents
                .iter()
                .filter(|row| row.previous_signatures)
                .count(),
            documents,
            skipped: listed.skipped,
            destination,
        }
    }
}

fn row_of(entry: &MassEntry, pages: Option<&PageSet>) -> MassSigningRowView {
    let (refusal, previous_signatures, pages_count) = match &entry.inspection {
        Inspection::Rejected(failure) => (Some(failure_of(failure)), false, None),
        Inspection::Admitted {
            previous_signatures,
            page_count,
        } => (None, *previous_signatures, *page_count),
    };
    MassSigningRowView {
        id: entry.id.clone(),
        name: name_of(&entry.input),
        folder: entry.shown_folder(),
        pages: pages_count,
        refusal,
        previous_signatures,
        pages_unresolved: pages_unresolved(pages, &entry.inspection),
        included: entry.included,
    }
}

fn failure_of(failure: &DocumentFailure) -> Failure {
    let detail = Path::new(&failure.detail);
    if detail.has_root() {
        return Failure::new(&failure.situation, name_of(detail));
    }
    Failure::new(&failure.situation, failure.detail.clone())
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

crossing! {
    /// Lo que salió de un documento: dónde cayó su firmado, o por qué no se firmó.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningOutcomeView {
        /// El asa de la fila.
        pub id: String,
        /// Nombre del fichero firmado, si se firmó.
        pub signed_name: Option<String>,
        /// La carpeta donde cayó, dentro del destino o junto al original; nada si el portal no la deja saber.
        pub signed_folder: Option<String>,
        /// Por qué no se firmó, si no se firmó; `cancelled` si se detuvo antes.
        pub failure: Option<Failure>,
        /// Si se firmó sin firma visible porque sus páginas no se resuelven en él.
        pub without_visible_signature: bool,
    }
}

impl MassSigningOutcomeView {
    /// Lo que salió del documento, con las carpetas contadas desde el destino.
    pub fn of(outcome: &DocumentOutcome, listed: &Listed, destination: &Path) -> Self {
        let id = listed
            .entries
            .iter()
            .find(|entry| entry.input == outcome.input)
            .map(|entry| entry.id.clone())
            .unwrap_or_default();
        let (signed_name, signed_folder, failure) = match &outcome.result {
            Ok(landing) => (
                Some(name_of(landing)),
                shown_landing_folder(landing, destination),
                None,
            ),
            Err(failure) => (None, None, Some(failure_of(failure))),
        };
        Self {
            id,
            signed_name,
            signed_folder,
            failure,
            without_visible_signature: outcome
                .warnings
                .iter()
                .any(|warning| warning == PAGE_NOT_FOUND),
        }
    }
}

fn shown_landing_folder(landing: &Path, destination: &Path) -> Option<String> {
    let folder = landing.parent()?;
    let Ok(inside) = folder.strip_prefix(destination) else {
        return containing_folder(landing);
    };
    let mut shown = std::path::PathBuf::from(name_of(destination));
    shown.push(inside);
    Some(shown.to_string_lossy().into_owned())
}

crossing! {
    /// El avance de la Firma en lote: el documento que acaba de salir y su posición.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningProgressView {
        /// Su posición en la lista, desde 1.
        pub position: usize,
        /// Cuántos documentos tiene la lista.
        pub total: usize,
        /// Lo que salió de él.
        pub outcome: MassSigningOutcomeView,
    }
}

crossing! {
    /// El resultado de la Firma en lote: cada documento y las cuentas del panel.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MassSigningReportView {
        /// Lo que salió de cada documento, en el orden de la lista.
        pub documents: Vec<MassSigningOutcomeView>,
        /// Cuántos se firmaron.
        pub signed: usize,
        /// Cuántos quedaron sin firmar.
        pub unsigned: usize,
        /// Cuántos se firmaron sin firma visible.
        pub without_visible_signature: usize,
        /// Cuántos ficheros se saltaron por no ser PDF.
        pub skipped: usize,
        /// Si se detuvo antes de llegar al final.
        pub stopped: bool,
    }
}

impl MassSigningReportView {
    /// El resultado, con las carpetas contadas desde el destino.
    pub fn of(report: &MassSigningReport, listed: &Listed, destination: &Path) -> Self {
        let documents: Vec<MassSigningOutcomeView> = report
            .outcomes
            .iter()
            .map(|outcome| MassSigningOutcomeView::of(outcome, listed, destination))
            .collect();
        let signed = report.signed();
        Self {
            without_visible_signature: documents
                .iter()
                .filter(|document| document.without_visible_signature)
                .count(),
            unsigned: documents.len() - signed,
            signed,
            documents,
            skipped: report.skipped,
            stopped: report.stopped,
        }
    }
}

#[cfg(test)]
mod tests;
