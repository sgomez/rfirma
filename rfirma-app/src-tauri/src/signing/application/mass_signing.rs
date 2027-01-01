//! La Firma en lote del escritorio vista desde la firma: lo que se comprueba de cada PDF antes del PIN y su ciclo con un solo secreto, el mismo recuadro y sus páginas resueltas en cada documento.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::documents::domain::document::Document;
use crate::documents::domain::mass_signing::{
    DocumentFailure, DocumentOutcome, Inspection, MassDocument, MassEntry, MassSigningSteps,
    StepFailure, WriteRefusal,
};
use crate::identity::domain::certificate::TokenCertificate;
use crate::signing::application::reading::signatures_of;
use crate::signing::application::session::{self, CycleFailure, DocumentToSign, SigningSession};
use crate::signing::domain::config::Placement;
use crate::signing::domain::{
    AdmissibleDocument, Format, PadesRect, PageSet, ResolvedPages, SigningChoice, Waivers,
};
use crate::signing::ports::{
    DocumentBytes, IsolateHost, PreviousSignaturesEngine, ProtectedSecret, Signer,
};

/// El aviso de un documento firmado sin firma visible porque sus páginas no se resuelven en él.
pub const PAGE_NOT_FOUND: &str = "pageNotFound";

const UNREADABLE: &str = "documentUnreadable";

/// Lo que se decidió para todo el lote: la firma, y el recuadro de la plantilla con las páginas tal como se escribieron.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchChoice {
    pub choice: SigningChoice,
    pub template: Option<(PadesRect, PageSet)>,
}

/// Lo que se sabe de un PDF antes del PIN: si se puede firmar, si ya trae firmas y cuántas páginas tiene.
pub fn inspected(bytes: &[u8], engine: &dyn PreviousSignaturesEngine) -> Inspection {
    if let Err(refusal) = AdmissibleDocument::check_for(Format::Pades, bytes, Waivers::NONE) {
        return Inspection::Rejected(DocumentFailure {
            situation: refusal.situation().to_owned(),
            detail: refusal.to_string(),
        });
    }
    match signatures_of(bytes, engine) {
        Ok(signatures) => match signatures.without_problems() {
            Ok(()) => Inspection::Admitted {
                previous_signatures: signatures.count() > 0,
                page_count: signatures.page_count(),
            },
            Err(refusal) => Inspection::Rejected(DocumentFailure {
                situation: refusal.situation().to_owned(),
                detail: refusal.to_string(),
            }),
        },
        Err(error) => Inspection::Rejected(DocumentFailure {
            situation: UNREADABLE.to_owned(),
            detail: error.to_string(),
        }),
    }
}

/// Si las páginas escritas no se resuelven en el documento, que entonces se firmaría sin firma visible.
pub fn pages_unresolved(pages: Option<&PageSet>, inspection: &Inspection) -> bool {
    match (pages, inspection) {
        (Some(pages), Inspection::Admitted { page_count, .. }) => {
            resolved_in(pages, *page_count).is_none()
        }
        _ => false,
    }
}

fn resolved_in(pages: &PageSet, page_count: Option<u32>) -> Option<ResolvedPages> {
    pages.resolved(page_count?).ok()
}

impl BatchChoice {
    /// La firma de un documento de esas páginas, o la misma sin firma visible si las de la plantilla no se resuelven en él.
    pub fn for_a_document_of(&self, page_count: Option<u32>) -> (SigningChoice, bool) {
        let Some((rect, pages)) = &self.template else {
            return (self.choice.clone(), false);
        };
        match resolved_in(pages, page_count) {
            Some(pages) => (
                SigningChoice {
                    placement: Some(Placement { rect: *rect, pages }),
                    ..self.choice.clone()
                },
                false,
            ),
            None => (
                SigningChoice {
                    placement: None,
                    content: None,
                    rubric: None,
                    ..self.choice.clone()
                },
                true,
            ),
        }
    }

    fn page_count_of(entry: &MassEntry) -> Option<u32> {
        match entry.inspection {
            Inspection::Admitted { page_count, .. } => page_count,
            Inspection::Rejected(_) => None,
        }
    }
}

/// Quien deja cada firmado en una ruta donde no hay nada, sin que se vea a medio escribir.
pub type NewFileWriter<'w> = dyn FnMut(&Path, &[u8]) -> Result<(), WriteRefusal> + 'w;

/// El ciclo de cada documento del lote del escritorio, con el secreto ya aceptado y lo que el mundo pone alrededor.
pub struct DesktopBatch<'a, I: IsolateHost> {
    pub files: &'a dyn DocumentBytes,
    pub signer: &'a dyn Signer,
    pub isolate: &'a I,
    pub certificate: &'a TokenCertificate,
    pub batch: &'a BatchChoice,
    pub secret: &'a ProtectedSecret,
    pub entries: &'a [MassEntry],
    pub write_new: &'a mut NewFileWriter<'a>,
    pub progress: &'a mut dyn FnMut(usize, usize, &DocumentOutcome),
    pub stop: &'a AtomicBool,
    pub told_as: &'a dyn Fn(CycleFailure) -> DocumentFailure,
}

impl<I: IsolateHost> MassSigningSteps for DesktopBatch<'_, I> {
    fn signed(&mut self, document: &MassDocument) -> Result<Vec<u8>, StepFailure> {
        let entry = self.entry_of(document);
        if let Inspection::Rejected(failure) = &entry.inspection {
            return Err(StepFailure::Document(failure.clone()));
        }
        let (choice, _) = self
            .batch
            .for_a_document_of(BatchChoice::page_count_of(entry));
        let session = SigningSession::default();
        let to_sign = DocumentToSign {
            handle: entry.id.clone(),
            document: Document::passing_through(document.input()),
        };
        session::begin(
            self.files,
            to_sign,
            self.certificate,
            &choice,
            self.signer,
            self.isolate,
            &session,
        )
        .and_then(|_| session::sign_on_token(self.signer, &session, self.secret))
        .and_then(|()| session::finish(self.isolate, &session))
        .map(|signed| signed.completed.into_signed_document())
        .map_err(|failure| StepFailure::of_the_document((self.told_as)(failure)))
    }

    fn warnings_of(&mut self, document: &MassDocument) -> Vec<String> {
        let (_, without_the_box) = self
            .batch
            .for_a_document_of(BatchChoice::page_count_of(self.entry_of(document)));
        if without_the_box {
            vec![PAGE_NOT_FOUND.to_owned()]
        } else {
            Vec::new()
        }
    }

    fn stop_requested(&mut self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn write_new(&mut self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
        (self.write_new)(path, bytes)
    }

    fn finished(&mut self, position: usize, total: usize, outcome: &DocumentOutcome) {
        (self.progress)(position, total, outcome);
    }
}

impl<I: IsolateHost> DesktopBatch<'_, I> {
    fn entry_of(&self, document: &MassDocument) -> &MassEntry {
        self.entries
            .iter()
            .find(|entry| entry.input == document.input())
            .expect("cada documento del lote sale de la lista")
    }
}

#[cfg(test)]
mod tests;
