//! Las órdenes de la Firma en lote del escritorio: elegir ficheros o una carpeta, recoger lo soltado, revisar, marcar, elegir la carpeta de salida, firmar con avance, detener, reintentar, volver a empezar y abrir el destino.

use std::path::Path;
use std::sync::atomic::Ordering;

use tauri::{Emitter as _, Manager as _, State};

use super::orders::SigningOrder;
use super::views_mass_signing::{
    MassSigningDestinationView, MassSigningListView, MassSigningOutcomeView,
    MassSigningProgressView, MassSigningReportView,
};
use crate::crossing::Failure;
use crate::documents::domain::mass_signing::{
    signed_one_by_one, DocumentFailure, MassSigning, MassSigningReport,
};
use crate::documents::{DocumentsRoot, Listed};
use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::ports::OriginWindow;
use crate::identity::IdentityRoot;
use crate::signing::application::mass_signing::{inspected, BatchChoice, DesktopBatch};
use crate::signing::domain::PageSet;
use crate::signing::ports::in_one_login;
use crate::signing::SigningRoot;

/// Nombre del evento con el que sale cada documento de la Firma en lote en cuanto se firma o no.
pub const MASS_SIGNING_PROGRESS: &str = "mass-signing-progress";

/// Añade a la Firma en lote los PDF elegidos con el diálogo de ficheros; nada si se cerró.
#[tauri::command(async)]
pub fn choose_mass_signing_files(
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<Option<MassSigningListView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed = documents
            .mass_signing_with_chosen_files(&|bytes| inspected(bytes, &signing.isolate))?;
        Ok(listed.map(|listed| list_view(&documents, &listed, None)))
    })
}

/// Añade a la Firma en lote los PDF de la carpeta elegida, con sus subcarpetas; nada si se cerró.
#[tauri::command(async)]
pub fn choose_mass_signing_folder(
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<Option<MassSigningListView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed = documents
            .mass_signing_with_a_chosen_folder(&|bytes| inspected(bytes, &signing.isolate))?;
        Ok(listed.map(|listed| list_view(&documents, &listed, None)))
    })
}

/// Añade a la Firma en lote lo último soltado en la ventana, ficheros y carpetas mezclados.
#[tauri::command(async)]
pub fn add_dropped_to_mass_signing(
    documents: State<'_, DocumentsRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<MassSigningListView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed =
            documents.mass_signing_with_the_dropped(&|bytes| inspected(bytes, &signing.isolate))?;
        Ok(list_view(&documents, &listed, None))
    })
}

/// La lista revisada contra las páginas escritas de la firma visible, si las hay.
#[tauri::command(async)]
pub fn review_mass_signing(
    pages: Option<PageSet>,
    documents: State<'_, DocumentsRoot>,
) -> Result<MassSigningListView, Failure> {
    crate::crossing::unless_it_panics(|| {
        Ok(list_view(
            &documents,
            &documents.mass_signing_listed(),
            pages.as_ref(),
        ))
    })
}

/// Marca o desmarca esos documentos de la lista y la devuelve revisada contra las páginas escritas.
#[tauri::command(async)]
pub fn mark_mass_signing(
    ids: Vec<String>,
    included: bool,
    pages: Option<PageSet>,
    documents: State<'_, DocumentsRoot>,
) -> Result<MassSigningListView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed = documents.mass_signing_marked(&ids, included)?;
        Ok(list_view(&documents, &listed, pages.as_ref()))
    })
}

/// Vuelve a revisar la misma lista con solo lo que quedó sin firmar marcado, con la configuración, la colocación y el destino conservados.
#[tauri::command(async)]
pub fn retry_mass_signing(
    pages: Option<PageSet>,
    documents: State<'_, DocumentsRoot>,
) -> Result<MassSigningListView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed = documents.mass_signing_retried()?;
        Ok(list_view(&documents, &listed, pages.as_ref()))
    })
}

/// Elige con el selector de carpeta del sistema la carpeta de salida de esta Firma en lote, sin tocar la preferencia; nada si se cerró (ADR-0011).
#[tauri::command(async)]
pub fn choose_mass_signing_destination(
    pages: Option<PageSet>,
    documents: State<'_, DocumentsRoot>,
) -> Result<Option<MassSigningListView>, Failure> {
    crate::crossing::unless_it_panics(|| {
        let listed = documents.mass_signing_with_a_chosen_destination()?;
        Ok(listed.map(|listed| list_view(&documents, &listed, pages.as_ref())))
    })
}

/// Firma la lista con un solo PIN, de uno en uno, y cuenta cada documento por `mass-signing-progress` en cuanto sale.
#[tauri::command(async)]
pub fn sign_mass_signing(
    order: SigningOrder,
    app_handle: tauri::AppHandle,
) -> Result<MassSigningReportView, Failure> {
    crate::crossing::unless_it_panics(|| {
        let documents = app_handle.state::<DocumentsRoot>();
        let batch = batch_choice_of(&order)?;
        let certificate = app_handle
            .state::<IdentityRoot>()
            .chosen(&order.certificate)?;
        let (listed, plan, destination) = documents.mass_signing_begun()?;
        let run = MassRun {
            app_handle: &app_handle,
            certificate: &certificate,
            listed: &listed,
            destination: destination.path(),
        };
        let reported = run.in_one_login(&batch, &plan);
        run.settled(reported)
    })
}

struct MassRun<'a> {
    app_handle: &'a tauri::AppHandle,
    certificate: &'a TokenCertificate,
    listed: &'a Listed,
    destination: &'a Path,
}

impl MassRun<'_> {
    fn in_one_login(
        &self,
        batch: &BatchChoice,
        plan: &MassSigning,
    ) -> Result<MassSigningReport, Failure> {
        let documents = self.app_handle.state::<DocumentsRoot>();
        let identity = self.app_handle.state::<IdentityRoot>();
        let signing = self.app_handle.state::<SigningRoot>();
        signing.stop_the_mass_signing.store(false, Ordering::SeqCst);
        let signer = identity.signer();
        in_one_login(&signer, self.certificate.reference(), || {
            let secret = super::prompted_secret::secret_for_the_batch_over(
                &signer,
                self.certificate,
                signing.prompter.as_ref(),
                signing.configuration().language,
                &ProtectedSecret::new(b""),
                OriginWindow::Main,
            )?;
            let mut write_new = |path: &Path, bytes: &[u8]| documents.files.write_new(path, bytes);
            let mut progress = |position, total, outcome: &_| {
                let _ = self.app_handle.emit(
                    MASS_SIGNING_PROGRESS,
                    MassSigningProgressView {
                        position,
                        total,
                        outcome: MassSigningOutcomeView::of(outcome, self.listed, self.destination),
                    },
                );
            };
            let mut steps = DesktopBatch {
                files: signing.files.as_ref(),
                signer: &signer,
                isolate: &signing.isolate,
                certificate: self.certificate,
                batch,
                secret: &secret,
                entries: &self.listed.entries,
                write_new: &mut write_new,
                progress: &mut progress,
                stop: &signing.stop_the_mass_signing,
                told_as: &|failure| {
                    let failure = Failure::from(failure);
                    DocumentFailure {
                        situation: failure.situation,
                        detail: failure.detail,
                    }
                },
            };
            signed_one_by_one(plan, &mut steps).map_err(|reason| Failure::new("unknown", reason))
        })
    }

    fn settled(
        &self,
        reported: Result<MassSigningReport, Failure>,
    ) -> Result<MassSigningReportView, Failure> {
        let documents = self.app_handle.state::<DocumentsRoot>();
        let report = reported.inspect_err(|_| documents.mass_signing_reopened())?;
        documents.mass_signing_finished(&report);
        if report.signed() > 0 {
            self.app_handle
                .state::<IdentityRoot>()
                .remember_the_certificate(self.certificate.reference());
        }
        Ok(MassSigningReportView::of(
            &report,
            self.listed,
            self.destination,
        ))
    }
}

/// Pide detener la Firma en lote: el documento en curso termina y los pendientes quedan sin firmar.
#[tauri::command(async)]
pub fn stop_mass_signing(signing: State<'_, SigningRoot>) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        signing.stop_the_mass_signing.store(true, Ordering::SeqCst);
        Ok(())
    })
}

/// Vacía la lista para firmar otros documentos, con la configuración conservada.
#[tauri::command(async)]
pub fn restart_mass_signing(
    documents: State<'_, DocumentsRoot>,
) -> Result<MassSigningListView, Failure> {
    crate::crossing::unless_it_panics(|| {
        documents.mass_signing_restarted();
        Ok(list_view(
            &documents,
            &documents.mass_signing_listed(),
            None,
        ))
    })
}

/// Abre la carpeta donde están los firmados de la Firma en lote (ADR-0011).
#[tauri::command(async)]
pub fn open_mass_signing_destination(
    app_handle: tauri::AppHandle,
    documents: State<'_, DocumentsRoot>,
) -> Result<(), Failure> {
    crate::crossing::unless_it_panics(|| {
        use tauri_plugin_opener::OpenerExt;

        let folder = documents.mass_signing_folder_of_the_signed()?;
        app_handle
            .opener()
            .open_path(folder.path().to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}

fn batch_choice_of(order: &SigningOrder) -> Result<BatchChoice, Failure> {
    let template = order
        .placement
        .as_ref()
        .map(|placement| Ok::<_, Failure>((placement.rect_on_its_page()?, placement.pages.clone())))
        .transpose()?;
    let choice = SigningOrder {
        placement: None,
        ..order.clone()
    }
    .choice()?;
    Ok(BatchChoice { choice, template })
}

fn list_view(
    documents: &DocumentsRoot,
    listed: &Listed,
    pages: Option<&PageSet>,
) -> MassSigningListView {
    MassSigningListView::of(listed, pages, destination_view(documents, listed))
}

fn destination_view(documents: &DocumentsRoot, listed: &Listed) -> MassSigningDestinationView {
    MassSigningDestinationView::of(
        documents.mass_signing_destination_folder(listed).name(),
        documents
            .mass_signing_destination()
            .err()
            .map(Failure::from),
        documents.mass_signing_beside_the_originals(listed),
        listed,
    )
}
