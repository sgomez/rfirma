//! La Firma masiva: una lista cerrada de documentos que se firman de uno en uno con una sola configuración, y lo que salió de cada uno; no es el lote de sede.

use std::path::{Path, PathBuf};

use super::naming::{numbered, signed_name, FIRST_NUMBER, MAX_NAMESAKES};

/// La situación de un firmado que no se ha podido escribir (ADR-0009).
pub const UNWRITABLE: &str = "folderUnwritable";

/// La situación de un firmado sin nombre libre entre los homónimos (ADR-0011).
pub const NO_FREE_NAME: &str = "noFreeName";

/// Un documento de la lista, que se lee al firmarlo y no antes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassDocument {
    input: PathBuf,
    landing_folder: Option<PathBuf>,
}

impl MassDocument {
    /// Un documento cuyo firmado cae junto a él (ADR-0011).
    pub fn beside_its_original(input: impl Into<PathBuf>) -> Self {
        Self {
            input: input.into(),
            landing_folder: None,
        }
    }

    /// Un documento cuyo firmado cae en el destino, con la carpeta que entró y su camino relativo si entró dentro de una (ADR-0011).
    pub fn in_destination(
        input: impl Into<PathBuf>,
        destination: &Path,
        inside: Option<(&str, &Path)>,
    ) -> Self {
        let landing_folder = match inside {
            Some((entered, relative)) => destination
                .join(entered)
                .join(relative.parent().unwrap_or(Path::new(""))),
            None => destination.to_path_buf(),
        };
        Self {
            input: input.into(),
            landing_folder: Some(landing_folder),
        }
    }

    /// La ruta del documento.
    pub fn input(&self) -> &Path {
        &self.input
    }

    /// El nombre del fichero, para contarlo.
    pub fn name(&self) -> String {
        self.input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn landing_candidates(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let folder = self
            .landing_folder
            .as_deref()
            .or(self.input.parent())
            .unwrap_or(Path::new(""));
        let name = signed_name(&self.name());
        std::iter::once(folder.join(&name)).chain(
            (FIRST_NUMBER..=MAX_NAMESAKES).map(move |number| folder.join(numbered(&name, number))),
        )
    }
}

/// La lista cerrada antes de firmar, y cuántos ficheros se saltaron por no ser PDF.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MassSigning {
    documents: Vec<MassDocument>,
    skipped: usize,
}

impl MassSigning {
    /// La lista con esos documentos, en ese orden.
    pub fn of(documents: Vec<MassDocument>, skipped: usize) -> Self {
        Self { documents, skipped }
    }

    /// Los documentos, en el orden en que se firman.
    pub fn documents(&self) -> &[MassDocument] {
        &self.documents
    }

    /// Cuántos ficheros se saltaron por no ser PDF.
    pub fn skipped(&self) -> usize {
        self.skipped
    }
}

/// Por qué un documento no se firmó: su situación del ADR-0009 en camelCase y el detalle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentFailure {
    pub situation: String,
    pub detail: String,
}

/// Lo que salió de un documento: dónde cayó su firmado, o por qué no se firmó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentOutcome {
    pub input: PathBuf,
    pub result: Result<PathBuf, DocumentFailure>,
    /// Los avisos de un documento firmado, como `pageNotFound`.
    pub warnings: Vec<String>,
}

/// Lo que salió de la Firma masiva entera.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassSigningReport {
    pub outcomes: Vec<DocumentOutcome>,
    pub skipped: usize,
}

impl MassSigningReport {
    /// Cuántos documentos se firmaron.
    pub fn signed(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.result.is_ok())
            .count()
    }

    /// Si se firmaron todos los documentos de la lista.
    pub fn all_signed(&self) -> bool {
        self.signed() == self.outcomes.len()
    }
}

/// Por qué no sale la firma de un documento: el documento, o la sesión, que no se abre y no deja firmar ninguno.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepFailure {
    Document(DocumentFailure),
    Unopened(String),
}

/// Por qué no se ha escrito un fichero nuevo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteRefusal {
    /// Ya hay algo con ese nombre, y no se toca.
    Taken,
    /// El disco ha fallado, y no queda nada a medio escribir.
    Failed(String),
}

/// Lo que el ciclo de la Firma masiva pide al mundo.
pub trait MassSigningSteps {
    /// El documento firmado, o por qué no.
    fn signed(&mut self, document: &MassDocument) -> Result<Vec<u8>, StepFailure>;

    /// Deja los bytes en una ruta donde no hay nada, sin que se vea nunca a medio escribir.
    fn write_new(&mut self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal>;

    /// Los avisos del documento que se acaba de firmar.
    fn warnings_of(&mut self, _document: &MassDocument) -> Vec<String> {
        Vec::new()
    }

    /// Cuenta lo que salió del documento en esa posición, en cuanto sale.
    fn finished(&mut self, position: usize, total: usize, outcome: &DocumentOutcome);
}

/// Firma los documentos de uno en uno, en el orden de la lista; un fallo de documento no para el lote, y una sesión que no se abre lo para sin firmar nada.
pub fn signed_one_by_one(
    signing: &MassSigning,
    steps: &mut dyn MassSigningSteps,
) -> Result<MassSigningReport, String> {
    let total = signing.documents.len();
    let mut outcomes = Vec::with_capacity(total);
    for (index, document) in signing.documents.iter().enumerate() {
        let result = match steps.signed(document) {
            Ok(bytes) => landed(document, &bytes, steps),
            Err(StepFailure::Document(failure)) => Err(failure),
            Err(StepFailure::Unopened(reason)) => return Err(reason),
        };
        let warnings = if result.is_ok() {
            steps.warnings_of(document)
        } else {
            Vec::new()
        };
        let outcome = DocumentOutcome {
            input: document.input.clone(),
            result,
            warnings,
        };
        steps.finished(index + 1, total, &outcome);
        outcomes.push(outcome);
    }
    Ok(MassSigningReport {
        outcomes,
        skipped: signing.skipped,
    })
}

fn landed(
    document: &MassDocument,
    bytes: &[u8],
    steps: &mut dyn MassSigningSteps,
) -> Result<PathBuf, DocumentFailure> {
    for candidate in document.landing_candidates() {
        match steps.write_new(&candidate, bytes) {
            Ok(()) => return Ok(candidate),
            Err(WriteRefusal::Taken) => continue,
            Err(WriteRefusal::Failed(detail)) => {
                return Err(DocumentFailure {
                    situation: UNWRITABLE.to_owned(),
                    detail,
                })
            }
        }
    }
    Err(DocumentFailure {
        situation: NO_FREE_NAME.to_owned(),
        detail: document.input.display().to_string(),
    })
}
