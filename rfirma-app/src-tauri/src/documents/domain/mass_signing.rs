//! La Firma en lote: una lista cerrada de documentos que se firman de uno en uno con una sola configuración, y lo que salió de cada uno; no es el lote que pide una sede.

use std::path::{Path, PathBuf};

use super::document::is_a_portal_grant;
use super::naming::{numbered, signed_name, FIRST_NUMBER, MAX_NAMESAKES};

/// La situación de un firmado que no se ha podido escribir (ADR-0009).
pub const UNWRITABLE: &str = "folderUnwritable";

/// La situación de un firmado sin nombre libre entre los homónimos (ADR-0011).
pub const NO_FREE_NAME: &str = "noFreeName";

/// La situación de un documento que quedó sin firmar porque se detuvo la Firma en lote.
pub const CANCELLED: &str = "cancelled";

const SESSION_SITUATIONS: [&str; 2] = ["tokenAbsent", "expiredSession"];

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

impl DocumentFailure {
    /// El fallo de esa situación, con el motivo por detalle.
    pub fn because(situation: &str, reason: impl std::fmt::Display) -> Self {
        Self {
            situation: situation.to_owned(),
            detail: reason.to_string(),
        }
    }
}

/// Lo que salió de un documento: dónde cayó su firmado, o por qué no se firmó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentOutcome {
    pub input: PathBuf,
    pub result: Result<PathBuf, DocumentFailure>,
    /// Los avisos de un documento firmado, como `pageNotFound`.
    pub warnings: Vec<String>,
}

/// Lo que salió de la Firma en lote entera.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassSigningReport {
    pub outcomes: Vec<DocumentOutcome>,
    pub skipped: usize,
    /// Si se detuvo a petición, antes de llegar al final de la lista.
    pub stopped: bool,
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
    /// La sesión con el token se ha perdido, y con ella no se firma ningún documento más.
    Session(DocumentFailure),
    Unopened(String),
}

impl StepFailure {
    /// El fallo de un documento, que es de la sesión si la tarjeta se ha retirado o la sesión ha caducado.
    pub fn of_the_document(failure: DocumentFailure) -> Self {
        if SESSION_SITUATIONS.contains(&failure.situation.as_str()) {
            Self::Session(failure)
        } else {
            Self::Document(failure)
        }
    }
}

/// Por qué no se ha escrito un fichero nuevo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteRefusal {
    /// Ya hay algo con ese nombre, y no se toca.
    Taken,
    /// El disco ha fallado, y no queda nada a medio escribir.
    Failed(String),
}

/// Lo que el ciclo de la Firma en lote pide al mundo.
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

    /// Si se ha pedido detener la Firma en lote; se mira antes de empezar cada documento.
    fn stop_requested(&mut self) -> bool {
        false
    }
}

/// Firma los documentos de uno en uno, en el orden de la lista; un fallo de documento no para el lote, una sesión que no se abre lo para sin firmar nada, y una sesión perdida o un «detener», en ese punto.
pub fn signed_one_by_one(
    signing: &MassSigning,
    steps: &mut dyn MassSigningSteps,
) -> Result<MassSigningReport, String> {
    let total = signing.documents.len();
    let mut outcomes = Vec::with_capacity(total);
    let mut left_unsigned: Option<DocumentFailure> = None;
    let mut stopped = false;
    for (index, document) in signing.documents.iter().enumerate() {
        if left_unsigned.is_none() && steps.stop_requested() {
            stopped = true;
            left_unsigned = Some(DocumentFailure {
                situation: CANCELLED.to_owned(),
                detail: "la Firma en lote se ha detenido".to_owned(),
            });
        }
        let result = match &left_unsigned {
            Some(failure) => Err(failure.clone()),
            None => match steps.signed(document) {
                Ok(bytes) => landed(document, &bytes, steps),
                Err(StepFailure::Document(failure)) => Err(failure),
                Err(StepFailure::Session(failure)) => {
                    left_unsigned = Some(failure.clone());
                    Err(failure)
                }
                Err(StepFailure::Unopened(reason)) => return Err(reason),
            },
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
        stopped,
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

/// Lo que se supo de un PDF de la lista al comprobarlo antes del PIN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    /// Se puede firmar: si ya trae firmas y cuántas páginas tiene, si se sabe.
    Admitted {
        previous_signatures: bool,
        page_count: Option<u32>,
    },
    /// No se puede firmar, y por qué.
    Rejected(DocumentFailure),
}

impl Inspection {
    /// Si se puede firmar.
    pub fn is_admitted(&self) -> bool {
        matches!(self, Self::Admitted { .. })
    }
}

/// Un PDF de la lista del escritorio: su asa, por dónde se lee, la carpeta que entró con su camino dentro y lo que se supo de él.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassEntry {
    pub id: String,
    pub input: PathBuf,
    pub inside: Option<(String, PathBuf)>,
    pub inspection: Inspection,
    /// Si va marcado para firmarse; uno rechazado nunca lo va.
    pub included: bool,
}

impl MassEntry {
    /// La carpeta que entró y el camino dentro de ella hasta el documento, o nada si entró suelto.
    pub fn shown_folder(&self) -> Option<String> {
        let (entered, relative) = self.inside.as_ref()?;
        let mut shown = PathBuf::from(entered);
        if let Some(parent) = relative.parent() {
            shown.push(parent);
        }
        Some(shown.to_string_lossy().into_owned())
    }

    /// El documento de la lista: junto al original si se puede y no vino del portal; si no, en el destino con su estructura (ADR-0011).
    pub fn landing_in(&self, destination: &Path, beside_the_original: bool) -> MassDocument {
        if beside_the_original && !is_a_portal_grant(&self.input) {
            return MassDocument::beside_its_original(&self.input);
        }
        MassDocument::in_destination(
            &self.input,
            destination,
            self.inside
                .as_ref()
                .map(|(entered, relative)| (entered.as_str(), relative.as_path())),
        )
    }
}

#[cfg(test)]
mod tests;
