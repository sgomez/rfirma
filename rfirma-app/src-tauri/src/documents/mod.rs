//! Contexto `documents` (ADR-0017): la raíz de composición, `DocumentsRoot`, y la fachada que presta a los vecinos.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use adapters::rubric::RubricStore;
use application::documents::OpenedDocuments;
use application::mass_signing::{self as mass, MassSigningList};
pub use application::mass_signing::{Listed, MassListError, MassPhase};
use application::single_destination::{self as single, SingleDestinations};
use domain::destination::{CheckedFolder, DestinationFolder};
use domain::document::Document;
use domain::error::DocumentError;
use domain::mass_signing::{Inspection, MassSigning, MassSigningReport};
use domain::told::{
    ChosenDestination, Destination, DroppedDocument, OpenedDocument, SignedDocument,
};
use ports::{DocumentFiles, DocumentsMemory};

use crate::crossing::Failure;

/// La raíz de `documents`: la carpeta por omisión, la rúbrica, lo abierto en esta sesión y la memoria.
pub struct DocumentsRoot {
    /// Carpeta de documentos del usuario por omisión.
    pub documents_folder: PathBuf,
    /// Almacén de la rúbrica (ADR-0012).
    pub rubric: RubricStore,
    /// Los documentos abiertos en esta sesión.
    pub opened: OpenedDocuments,
    /// Los destinos de una sola firma elegidos en esta sesión.
    pub single_destinations: SingleDestinations,
    /// Lo que la memoria entre sesiones guarda de los documentos.
    pub memory: Arc<dyn DocumentsMemory + Send + Sync>,
    /// El disco donde viven los documentos.
    pub files: Arc<dyn DocumentFiles + Send + Sync>,
    /// Diálogos del sistema operativo a través del portal.
    pub portal: Arc<dyn ports::PortalDialogs + Send + Sync>,
    /// La lista de la Firma en lote de esta sesión.
    pub mass: MassSigningList,
    /// Lo último soltado que abre la Firma en lote, hasta que la ventana lo recoge.
    pub dropped_for_mass_signing: Mutex<Vec<PathBuf>>,
}

impl DocumentsRoot {
    /// La carpeta de destino elegida, o la de documentos por omisión.
    pub fn chosen_folder(&self) -> DestinationFolder {
        application::documents::chosen_folder(self.memory.as_ref(), self.documents_folder.clone())
    }

    /// La carpeta de destino, o la de documentos por omisión, solo si existe.
    pub fn existing_chosen_folder(&self) -> Option<PathBuf> {
        application::documents::existing_destination(self.files.as_ref(), &self.chosen_folder())
    }

    /// El documento abierto tras el asa.
    pub fn opened_document(&self, handle: &str) -> Result<Document, DocumentError> {
        application::documents::opened_document(&self.opened, handle)
    }

    /// Los bytes del documento tras el asa.
    pub fn bytes_of(&self, handle: &str) -> Result<Vec<u8>, DocumentError> {
        application::documents::bytes_of(self.files.as_ref(), &self.opened, handle)
    }

    /// Si del documento tras el asa se guarda rastro en la bandeja.
    pub fn is_remembered(&self, handle: &str) -> bool {
        self.opened_document(handle)
            .is_ok_and(|document| document.is_remembered())
    }

    /// Apunta un documento sin rastro y devuelve su asa.
    pub fn open_unrecorded(&self, path: PathBuf) -> String {
        self.opened.mint(Document::passing_through(path))
    }

    fn landing_folder(&self, document: &Document) -> DestinationFolder {
        application::documents::landing_folder(
            self.memory.as_ref(),
            self.documents_folder.clone(),
            document,
        )
    }

    /// Deja el firmado en el destino de esta firma, o donde diga el modo de destino, y dice dónde cayó.
    pub fn deliver(
        &self,
        document: &Document,
        signed: &[u8],
        single_destination: Option<&str>,
    ) -> Result<(PathBuf, SignedDocument), DocumentError> {
        let Some(id) = single_destination else {
            return application::documents::deliver(
                self.files.as_ref(),
                &self.landing_folder(document),
                document,
                signed,
            );
        };
        let chosen = single::chosen(&self.single_destinations, id)?;
        single::deliver(self.files.as_ref(), &chosen, signed)
    }

    /// Dónde caerá el documento: en el destino de esta firma, o donde diga el modo de destino.
    pub fn where_it_lands(
        &self,
        document: &Document,
        single_destination: Option<&str>,
    ) -> Result<Destination, DocumentError> {
        let Some(id) = single_destination else {
            return Ok(application::documents::where_it_lands(
                self.files.as_ref(),
                &self.landing_folder(document),
                document,
            ));
        };
        let chosen = single::chosen(&self.single_destinations, id)?;
        Ok(single::where_it_lands(self.files.as_ref(), &chosen))
    }

    /// Abre el diálogo de guardar para elegir el destino de una sola firma.
    pub fn choose_single_destination(
        &self,
        document: &Document,
    ) -> Result<Option<ChosenDestination>, String> {
        single::choose(
            self.portal.as_ref(),
            self.files.as_ref(),
            &self.single_destinations,
            &self.chosen_folder(),
            document,
        )
    }

    /// Pregunta dónde guardar un PDF que no está en este equipo y lo deja ahí, sin rastro en la bandeja; nada si se cerró el diálogo.
    pub fn save_a_copy(
        &self,
        proposed: &str,
        pdf: &[u8],
    ) -> Result<Option<OpenedDocument>, DocumentError> {
        let document = Document::passing_through(domain::naming::safe_name(proposed));
        let Some(chosen) = self
            .choose_single_destination(&document)
            .map_err(DocumentError::FolderUnwritable)?
        else {
            return Ok(None);
        };
        let (landing, _) = self.deliver(&document, pdf, Some(&chosen.id))?;
        Ok(Some(application::documents::note_opened_unrecorded(
            self.files.as_ref(),
            &self.opened,
            landing,
        )))
    }

    /// Anota el firmado en la bandeja con la prueba de que hubo un ciclo.
    pub fn note_signed(&self, landing: &Path, proof: &crate::signing::domain::CompletedCycle) {
        application::recents::note_signed(
            self.memory.as_ref(),
            self.files.as_ref(),
            landing,
            proof,
        );
    }

    /// Lo que se le cuenta a la ventana de las rutas que llegaron de fuera.
    pub fn what_was_dropped(&self, paths: &[PathBuf]) -> Option<DroppedDocument> {
        application::documents::dropped_document(self.files.as_ref(), paths, &self.opened)
    }

    /// Lo que se le cuenta a la ventana del fichero que llega para ver sus firmas, sea o no un PDF.
    pub fn what_was_handed_over_to_see_its_signatures(
        &self,
        paths: &[PathBuf],
    ) -> Option<DroppedDocument> {
        application::documents::handed_over_to_see_its_signatures(
            self.files.as_ref(),
            paths,
            &self.opened,
        )
    }
}

impl DocumentsRoot {
    /// Qué abriría soltar estas rutas, mientras se arrastran encima de la ventana.
    pub fn what_dragging_would_open(&self, paths: &[PathBuf]) -> Option<mass::Dragged> {
        mass::dragged(self.files.as_ref(), paths)
    }

    /// Guarda lo soltado si abre la Firma en lote —varios ficheros o alguna carpeta— y dice si lo abre.
    pub fn held_for_mass_signing(&self, paths: &[PathBuf]) -> bool {
        if !mass::is_for_mass_signing(self.files.as_ref(), paths) {
            return false;
        }
        *crate::lock(&self.dropped_for_mass_signing) = paths.to_vec();
        true
    }

    /// Añade a la Firma en lote lo último soltado que la abría.
    pub fn mass_signing_with_the_dropped(
        &self,
        inspect: &dyn Fn(&[u8]) -> Inspection,
    ) -> Result<Listed, MassListError> {
        let paths = std::mem::take(&mut *crate::lock(&self.dropped_for_mass_signing));
        mass::dropped(
            self.files.as_ref(),
            &self.opened,
            &self.mass,
            &paths,
            inspect,
        )
    }

    /// Añade a la Firma en lote los ficheros elegidos con el diálogo; nada si se cerró.
    pub fn mass_signing_with_chosen_files(
        &self,
        inspect: &dyn Fn(&[u8]) -> Inspection,
    ) -> Result<Option<Listed>, MassListError> {
        mass::chosen_files(
            self.portal.as_ref(),
            self.files.as_ref(),
            &self.opened,
            &self.mass,
            inspect,
        )
    }

    /// Añade a la Firma en lote la carpeta elegida con el diálogo; nada si se cerró.
    pub fn mass_signing_with_a_chosen_folder(
        &self,
        inspect: &dyn Fn(&[u8]) -> Inspection,
    ) -> Result<Option<Listed>, MassListError> {
        mass::chosen_folder(
            self.portal.as_ref(),
            self.files.as_ref(),
            &self.opened,
            &self.mass,
            inspect,
        )
    }

    /// Marca o desmarca esos documentos de la Firma en lote y devuelve la lista revisada.
    pub fn mass_signing_marked(
        &self,
        ids: &[String],
        included: bool,
    ) -> Result<Listed, MassListError> {
        mass::marked(&self.mass, ids, included)
    }

    /// Elige la carpeta de salida de esta Firma en lote con el selector de carpeta; nada si se cerró.
    pub fn mass_signing_with_a_chosen_destination(&self) -> Result<Option<Listed>, MassListError> {
        mass::chosen_destination(self.portal.as_ref(), self.files.as_ref(), &self.mass)
    }

    /// La carpeta de destino de la Firma en lote: la elegida para ella o la preferencia.
    pub fn mass_signing_destination_folder(&self, listed: &Listed) -> DestinationFolder {
        mass::destination_of(self.memory.as_ref(), &self.documents_folder, listed)
    }

    /// Vuelve a revisar la lista de la Firma en lote con solo lo que quedó sin firmar marcado.
    pub fn mass_signing_retried(&self) -> Result<Listed, MassListError> {
        mass::retried(&self.mass)
    }

    /// La lista de la Firma en lote tal como está.
    pub fn mass_signing_listed(&self) -> Listed {
        mass::listed_now(&self.mass)
    }

    /// Cierra la lista de la Firma en lote y dice dónde cae cada documento, con la carpeta de destino ya comprobada (ADR-0011).
    pub fn mass_signing_begun(&self) -> Result<(Listed, MassSigning, CheckedFolder), Failure> {
        let listed = mass::begun(&self.mass)?;
        match mass::planned(
            self.memory.as_ref(),
            self.files.as_ref(),
            &self.documents_folder,
            &listed,
        ) {
            Ok((signing, destination)) => Ok((listed, signing, destination)),
            Err(error) => {
                mass::reopened(&self.mass);
                let failure = Failure::from(error);
                Err(Failure::new(
                    &failure.situation,
                    self.mass_signing_destination_folder(&listed).name(),
                ))
            }
        }
    }

    /// Dónde caería ahora la Firma en lote: la carpeta de destino, comprobada o con por qué no vale.
    pub fn mass_signing_destination(&self) -> Result<CheckedFolder, DocumentError> {
        mass::planned(
            self.memory.as_ref(),
            self.files.as_ref(),
            &self.documents_folder,
            &Listed {
                entries: Vec::new(),
                ..self.mass_signing_listed()
            },
        )
        .map(|(_, destination)| destination)
    }

    /// La carpeta que enseña lo que firmó la Firma en lote, si existe.
    pub fn mass_signing_folder_of_the_signed(&self) -> Result<CheckedFolder, DocumentError> {
        Ok(application::documents::checked(
            self.files.as_ref(),
            &mass::folder_of_the_signed(self.memory.as_ref(), &self.documents_folder, &self.mass),
        )?)
    }

    /// Cuántos documentos de la lista caerían junto a su original.
    pub fn mass_signing_beside_the_originals(&self, listed: &Listed) -> usize {
        mass::beside_the_originals(self.memory.as_ref(), listed)
    }

    /// La Firma en lote vuelve a revisar su lista, porque no llegó a firmar nada.
    pub fn mass_signing_reopened(&self) {
        mass::reopened(&self.mass);
    }

    /// La Firma en lote ha terminado y enseña su resultado.
    pub fn mass_signing_finished(&self, report: &MassSigningReport) {
        mass::finished(&self.mass, report);
    }

    /// Vacía la lista de la Firma en lote para firmar otros documentos.
    pub fn mass_signing_restarted(&self) {
        mass::restarted(&self.mass);
    }
}

#[cfg(test)]
mod tests;
