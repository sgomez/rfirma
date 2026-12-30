//! Las órdenes del trámite de sede, dos de ellas por el diálogo del portal: desempaquetar, llamar a `app/errand/` y traducir; ninguna decide ni guarda estado propio.

use tauri::State;

use crate::identity::IdentityRoot;
use crate::site::SiteRoot;

use super::views::SiteErrandView;
use super::window::{self as site_window, SITE_WINDOW};
use crate::crossing::Failure;
use crate::identity::adapters::tauri::install_certificate_over;
use crate::identity::adapters::views::SecretView;
use crate::identity::ports::OriginWindow;
use crate::signing::adapters::orders::PlacementOrder;
use crate::signing::SigningRoot;
use crate::site::application::errand::{consent, Choice};

/// Cierra la ventana del trámite de sede.
#[tauri::command(async)]
pub fn close_site_window(app: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app, || {
        use tauri::Manager as _;

        if let Some(window) = app.get_webview_window(SITE_WINDOW) {
            let _ = window.close();
        }
        Ok(())
    })
}

/// Identifica a la persona ante la sede con el certificado elegido.
#[tauri::command(async)]
pub fn site_identify(
    certificate: String,
    use_by_default: Option<bool>,
    app_handle: tauri::AppHandle,
) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let choice = Choice::of(&certificate).with_the_box(use_by_default);
        site_window::with_the_desk(&app_handle, |desk, live| consent(desk, choice, live))?;
        Ok(())
    })
}

/// Cancela el trámite ante la sede.
#[tauri::command(async)]
pub fn site_decline(site: State<'_, SiteRoot>) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        crate::site::application::errand::decline(&site.errand);
        Ok(())
    })
}

/// Inicia la firma del trámite de sede con el certificado elegido (ADR-0001).
#[tauri::command(async)]
pub fn site_begin_signing(
    certificate: String,
    use_by_default: Option<bool>,
    app_handle: tauri::AppHandle,
) -> Result<SecretView, Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let choice = Choice::of(&certificate).with_the_box(use_by_default);
        let consented =
            site_window::with_the_desk(&app_handle, |desk, live| consent(desk, choice, live))?;
        match consented {
            crate::site::application::errand::Consented::SigningWith(secret) => {
                Ok(SecretView::from(secret))
            }
            crate::site::application::errand::Consented::IdentityHandedOver => Err(Failure::new(
                "siteErrandNotLive",
                "lo que habia pendiente era una identificacion, y ya se ha entregado",
            )),
        }
    })
}

/// Sigue con la firma tras confirmar lo que el validador del original señaló (`checkSignatures`).
#[tauri::command(async)]
pub fn site_confirm_signatures(app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let moved = site_window::with_the_desk(&app_handle, |desk, live| {
            crate::site::application::errand::confirm(desk, live)
        })?;
        site_window::publish_what_moved(&app_handle, Some(moved));
        Ok(())
    })
}

/// Cierra el diálogo del área de la firma visible con la que marcó la persona, o sin ninguna si lo canceló; `false` si la sede ya tiene su respuesta.
#[tauri::command(async)]
pub fn site_mark_area(
    area: Option<PlacementOrder>,
    app_handle: tauri::AppHandle,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        use tauri::Manager as _;

        let marked = area.as_ref().map(PlacementOrder::placement).transpose()?;
        let site = app_handle.state::<SiteRoot>();
        let after = crate::site::application::errand::area_marked(&site.errand, marked.as_ref())?;
        let goes_on = after == crate::site::application::errand::AfterTheArea::Consenting;
        if goes_on {
            site_window::publish_the_moment(&app_handle);
        }
        Ok(goes_on)
    })
}

/// Amplía la ventana del consentimiento a la forma de ver los documentos, o la devuelve a su tamaño.
#[tauri::command(async)]
pub fn site_expand_window(expanded: bool, app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        site_window::expand_the_window(&app_handle, expanded);
        Ok(())
    })
}

/// Abre con la aplicación del sistema una copia temporal del documento de la sede, según el tipo que rFirma detecta en sus bytes (ADR-0050).
#[tauri::command(async)]
pub fn site_open_with(
    document: String,
    app_handle: tauri::AppHandle,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        use tauri_plugin_opener::OpenerExt;

        let copy = site_window::with_the_desk(&app_handle, |desk, live| {
            crate::site::application::errand::copy_to_open(desk, live, &document, &|handle| {
                documents
                    .bytes_of(handle)
                    .map_err(|error| error.to_string())
            })
        })?;
        app_handle
            .opener()
            .open_path(copy.to_string_lossy(), None::<&str>)
            .map_err(|error| Failure::new("unknown", error.to_string()))
    })
}

/// Prepara en el trámite la vista de la factura tras el asa para el marco aislado; `false` si no tiene vista (ADR-0051).
#[tauri::command(async)]
pub fn site_prepare_invoice_view(
    document: String,
    site: State<'_, SiteRoot>,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        Ok(crate::site::application::errand::prepare_the_invoice_view(
            &site.errand,
            &document,
            &|handle| {
                documents
                    .bytes_of(handle)
                    .map_err(|error| error.to_string())
            },
            &super::invoice_view::invoice_html,
        ))
    })
}

/// Postfirma del trámite de sede y entrega del resultado a la sede, o el paso al guardado
/// del portal si la firma venía de `signandsave`.
#[tauri::command(async)]
pub fn site_finish_signing(app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let moved = site_window::with_the_desk(&app_handle, |desk, live| {
            crate::site::application::errand::finish(desk, live)
        })?;
        site_window::publish_what_moved(&app_handle, moved);
        Ok(())
    })
}

/// Abre el diálogo para instalar un certificado desde la ventana de sede.
#[tauri::command(async)]
pub fn site_install_certificate(
    app_handle: tauri::AppHandle,
    identity: State<'_, IdentityRoot>,
    signing: State<'_, SigningRoot>,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        install_certificate_over(app_handle.clone(), &identity, &signing, OriginWindow::Site)
    })
}

/// Descarta el aviso del cliente web antiguo y sigue con el arranque que retenía.
#[tauri::command(async)]
pub fn site_dismiss_the_warning(app_handle: tauri::AppHandle) -> Result<(), Failure> {
    let on_panic = app_handle.clone();
    crate::site::adapters::panic::unless_it_panics_in(&on_panic, || {
        use tauri::Manager as _;

        // El canal se abre con `block_on`, que no cabe en un hilo del runtime asíncrono.
        std::thread::spawn(move || {
            crate::site::application::errand::dismiss_the_warning(
                &app_handle.state::<SiteRoot>().errand,
            );
            site_window::publish_the_moment(&app_handle);
        });
        Ok(())
    })
}

/// Vuelve a consultar los certificados disponibles en el trámite de sede.
#[tauri::command(async)]
pub fn site_look_again(app_handle: tauri::AppHandle) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        let looked = site_window::with_the_desk(&app_handle, |desk, live| {
            crate::site::application::errand::look_again(desk, live)
        });
        site_window::publish_what_moved(&app_handle, looked);
        Ok(())
    })
}

/// Permite SHA-1 solo en la operación en curso, antes de consentir la firma (ADR-0023).
#[tauri::command(async)]
pub fn site_allow_sha1_once(site: State<'_, SiteRoot>) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        site.errand.allow_sha1_once();
        Ok(())
    })
}

/// El nombre base y la ruta de cada fichero que la persona eligió.
fn named_paths(chosen: Vec<std::path::PathBuf>) -> Vec<(String, std::path::PathBuf)> {
    chosen
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned();
            (name, path)
        })
        .collect()
}

/// Un rechazo porque no hay ningún guardado o ninguna carga pendiente que atender.
fn nothing_pending(what: &str) -> Failure {
    Failure::new(
        "siteErrandNotLive",
        format!("no hay {what} pendiente que atender"),
    )
}

/// Las carpetas donde abrir el diálogo si la sede no declara ninguna.
fn known_folders(
    documents: &crate::documents::DocumentsRoot,
) -> crate::site::application::errand::KnownFolders {
    crate::site::application::errand::KnownFolders {
        destination: documents.existing_chosen_folder(),
        home: crate::desktop::adapters::paths::home_folder().ok(),
    }
}

/// Las pistas para el diálogo de guardado del portal que declaró la sede.
fn dialog_clues_for_saving(
    consent: &crate::site::application::errand::SavingConsent,
    folders: &crate::site::application::errand::KnownFolders,
) -> crate::documents::ports::DialogClues {
    crate::documents::ports::DialogClues {
        title: consent.title.clone(),
        filename: consent.filename.clone(),
        extensions: consent.extensions.clone(),
        description: consent.description.clone(),
        starting_folder: consent.dialog_folder(folders),
    }
}

/// El diálogo de guardado se cerró sin elegir ningún destino.
fn save_cancelled() -> Failure {
    Failure::new(
        "saveCancelled",
        "el dialogo de guardado se cerro sin elegir nada",
    )
}

/// El diálogo de carga se cerró sin elegir ningún fichero.
fn load_cancelled() -> Failure {
    Failure::new(
        "loadCancelled",
        "el dialogo de carga se cerro sin elegir nada",
    )
}

/// Traduce el desenlace de un guardado a lo que espera la ventana: `true` si hay que enseñar el
/// desenlace de guardado, `false` si el guardado era el cierre de un `signandsave` que ya se
/// enseñó como firmado.
fn told_of_saving(outcome: &crate::site::application::errand::SiteOutcome) -> bool {
    matches!(
        outcome,
        crate::site::application::errand::SiteOutcome::Saved
    )
}

/// El destino elegido no se dejó escribir: el guardado sigue pendiente y la ventana vuelve a pedir destino.
fn destination_unwritable(detail: String) -> Failure {
    Failure::new("saveDestinationUnwritable", detail)
}

/// Escribe donde la persona eligió, o cancela si cerró el diálogo sin elegir.
fn write_where_chosen(
    chosen: Option<std::path::PathBuf>,
    consent: &crate::site::application::errand::SavingConsent,
    scratch: &dyn crate::site::ports::Scratch,
    live: &crate::site::application::errand::LiveErrand,
) -> Result<bool, Failure> {
    let Some(path) = chosen else {
        crate::site::application::errand::decline(live);
        return Err(save_cancelled());
    };
    let outcome = crate::site::application::errand::saved(
        scratch,
        &path,
        &consent.data,
        consent.signer_der.as_deref(),
        live,
    )
    .map_err(destination_unwritable)?;
    Ok(told_of_saving(&outcome))
}

/// Abre el diálogo de guardado del portal y escribe el fichero donde la persona eligió
/// (ADR-0011). `true` cuando hay que enseñar el desenlace de guardado a la ventana.
#[tauri::command(async)]
pub fn site_save_file(
    app_handle: tauri::AppHandle,
    site: State<'_, SiteRoot>,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        let _ = app_handle;
        let Some(consent) = site.errand.the_saving_pending() else {
            return Err(nothing_pending("ningun guardado"));
        };

        let clues = dialog_clues_for_saving(&consent, &known_folders(&documents));
        let chosen = site
            .portal
            .save_file(&clues)
            .map_err(|error| Failure::new("documentUnreadable", error))?;
        write_where_chosen(chosen, &consent, site.scratch.as_ref(), &site.errand)
    })
}

/// Las pistas para el selector de carga del portal que declaró la sede.
fn dialog_clues_for_loading(
    consent: &crate::site::application::errand::LoadingConsent,
    folders: &crate::site::application::errand::KnownFolders,
) -> crate::documents::ports::DialogClues {
    crate::documents::ports::DialogClues {
        title: consent.title.clone(),
        filename: consent.filename.clone(),
        extensions: consent.extensions.clone(),
        description: consent.description.clone(),
        starting_folder: consent.dialog_folder(folders),
    }
}

/// Traduce en qué quedó la carga a lo que espera la ventana: el paso que sigue si el trámite
/// continúa (`signandsave` con el documento ya elegido), o cuántos ficheros entregó si terminó
/// ahí mismo.
fn told_of_loading(
    completion: crate::site::application::errand::LoadCompletion,
) -> Result<
    (
        Option<crate::site::application::errand::ErrandStep>,
        Option<u32>,
    ),
    Failure,
> {
    use crate::site::application::errand::{LoadCompletion, SiteOutcome, SiteRefusal};
    match completion {
        LoadCompletion::Continues(step) => Ok((Some(step), None)),
        LoadCompletion::Delivered(SiteOutcome::Refused(SiteRefusal::CannotLoadData(detail))) => {
            Err(Failure::new("cannotLoadData", detail))
        }
        // Cualquier otro rechazo ya entregado a la sede: traducción única (ADR-0009).
        LoadCompletion::Delivered(SiteOutcome::Refused(refusal)) => {
            Err(super::frontier::told(&refusal).0)
        }
        LoadCompletion::Delivered(SiteOutcome::Loaded(files)) => {
            Ok((None, Some(files.len() as u32)))
        }
        LoadCompletion::Delivered(_) => Ok((None, None)),
    }
}

/// Lee lo que la persona eligió y continúa el trámite, o cancela si no eligió nada: si el
/// selector esperaba documento para `signandsave`, el paso que sigue no es una entrega a la
/// sede, sino el consentimiento de firma.
fn load_chosen<E: crate::site::ports::FilterEngine, P: crate::site::ports::PolicyEngine>(
    chosen: Vec<std::path::PathBuf>,
    desk: &crate::site::application::errand::ErrandDesk<'_, E, P>,
    live: &crate::site::application::errand::LiveErrand,
) -> Result<
    (
        Option<crate::site::application::errand::ErrandStep>,
        Option<u32>,
    ),
    Failure,
> {
    if chosen.is_empty() {
        crate::site::application::errand::decline(live);
        return Err(load_cancelled());
    }
    let named = named_paths(chosen);
    told_of_loading(crate::site::application::errand::document_chosen(
        desk, &named, live,
    ))
}

/// Abre el selector de carga del portal y continúa el trámite con lo que la persona eligió
/// (ADR-0011). El valor devuelto es cuántos ficheros entregó a la sede, o `None` si el trámite
/// sigue con un paso más.
#[tauri::command(async)]
pub fn site_load_files(
    app_handle: tauri::AppHandle,
    site: State<'_, SiteRoot>,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<Option<u32>, Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        let (moved, delivered) = site_window::with_the_desk(&app_handle, |desk, live| {
            let Some(consent) = live.the_loading_pending() else {
                return Err(nothing_pending("ninguna carga"));
            };

            let clues = dialog_clues_for_loading(&consent, &known_folders(&documents));
            let chosen = if consent.multiple {
                site.portal.pick_files(&clues)
            } else {
                site.portal
                    .pick_file(&clues)
                    .map(|opt| opt.into_iter().collect())
            }
            .map_err(|error| Failure::new("documentUnreadable", error))?;

            load_chosen(chosen, desk, live)
        })?;
        site_window::publish_what_moved(&app_handle, moved);
        Ok(delivered)
    })
}

/// Las pistas del diálogo de guardado para lo que se descarga: su nombre y su extensión.
fn dialog_clues_for_downloading(
    download: &crate::site::domain::download::Download,
    folders: &crate::site::application::errand::KnownFolders,
) -> crate::documents::ports::DialogClues {
    let clues = crate::documents::ports::DialogClues::new().with_filename(download.name.clone());
    let clues = match download.name.rsplit_once('.') {
        Some((_, extension)) => clues.with_filter(extension.to_uppercase(), &[extension]),
        None => clues,
    };
    match folders.download_folder() {
        Some(folder) => clues.with_starting_folder(folder),
        None => clues,
    }
}

/// Guarda tal cual, donde elija la persona, el documento del consentimiento tras el asa; `false` si cerró el diálogo.
#[tauri::command(async)]
pub fn site_download_document(
    document: String,
    site: State<'_, SiteRoot>,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        Ok(crate::site::application::errand::download_one(
            &site.errand,
            &document,
            &|handle| {
                documents
                    .bytes_of(handle)
                    .map_err(|error| error.to_string())
            },
            |download| {
                site.portal.save_file(&dialog_clues_for_downloading(
                    download,
                    &known_folders(&documents),
                ))
            },
            site.scratch.as_ref(),
        )?)
    })
}

/// Guarda donde elija la persona un `.zip` con los documentos del consentimiento y su `SHA256SUMS`; `false` si cerró el diálogo.
#[tauri::command(async)]
pub fn site_download_all(
    site: State<'_, SiteRoot>,
    documents: State<'_, crate::documents::DocumentsRoot>,
) -> Result<bool, Failure> {
    crate::site::adapters::panic::unless_it_panics(&site.errand, || {
        Ok(crate::site::application::errand::download_all(
            &site.errand,
            &|handle| {
                documents
                    .bytes_of(handle)
                    .map_err(|error| error.to_string())
            },
            |download| {
                site.portal.save_file(&dialog_clues_for_downloading(
                    download,
                    &known_folders(&documents),
                ))
            },
            site.scratch.as_ref(),
        )?)
    })
}

/// Instala la CA local en los almacenes NSS del usuario (ADR-0005).
#[tauri::command(async)]
pub fn install_local_ca(
    app_handle: tauri::AppHandle,
    site: State<'_, SiteRoot>,
) -> Result<(), Failure> {
    crate::site::adapters::panic::unless_it_panics_in(&app_handle, || {
        crate::site::application::startup::repair_the_local_ca(
            &site.trust,
            &site.held_channel,
            &site.errand,
        );
        site_window::publish_the_moment(&app_handle);
        Ok(())
    })
}

/// Consulta el momento actual del trámite de sede.
#[tauri::command]
pub fn read_site_errand(site: State<'_, SiteRoot>) -> Option<SiteErrandView> {
    let origin = site.errand.origin();
    site.errand
        .moment()
        .map(|moment| SiteErrandView::of(&moment, &origin))
}

#[cfg(test)]
mod tests;
