//! Los ajustes como `Preferences`, puros: cómo se enseñan y cómo se combinan; no los guarda, eso es de la orden (ADR-0010, ADR-0011).

use crate::documents::domain::destination::{DestinationFolder, DestinationMode};
use crate::signing::application::configuration_memory::{
    Configuration, Theme, SETUP_WIZARD_VERSION,
};
use crate::signing::domain::Language;

/// La configuración tal como la enseña y la devuelve la ventana de preferencias (ADR-0011).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// Idioma seleccionado.
    pub language: String,
    /// Nombre de la carpeta de destino.
    pub destination: String,
    /// Si el firmado cae junto al original o en la carpeta de destino.
    pub destination_mode: DestinationMode,
    /// Si se recuerda la última configuración de firma visible.
    pub remember_visible_signature: bool,
    /// Si se conserva el historial de actividad reciente.
    pub remember_activity: bool,
    /// Si se notifica la disponibilidad de nuevas versiones.
    pub notify_new_version: bool,
    /// Tema visual de la ventana.
    pub theme: Theme,
    /// Si la plataforma permite guardar junto al original.
    pub offers_the_original_folder: bool,
    /// Si el asistente del primer arranque ya se ha visto.
    pub setup_wizard_seen: bool,
    /// Si el botón de consentir de la ventana de sede espera una cuenta atrás.
    pub consent_countdown: bool,
    /// Si se muestra la bienvenida al abrir sin documento.
    pub show_welcome: bool,
    /// Si la sede puede elegir sola el único certificado candidato (ADR-0032).
    pub honour_automatic_selection: bool,
    /// Si se permite firmar con SHA-1 fuera de XML.
    pub allow_sha1: bool,
}

/// Resuelve el idioma soportado a partir de su código o devuelve castellano por omisión.
pub fn language_of(tag: &str) -> Language {
    match tag {
        "ca" => Language::Catalan,
        "eu" => Language::Basque,
        "gl" => Language::Galician,
        "en" => Language::English,
        _ => Language::Spanish,
    }
}

/// Proyecta la configuración guardada como preferencias para la ventana.
pub fn shown(configuration: &Configuration, documents_folder: &std::path::Path) -> Preferences {
    let folder = configuration
        .destination
        .clone()
        .unwrap_or_else(|| DestinationFolder::at(documents_folder));
    Preferences {
        language: configuration.language.tag().to_owned(),
        destination: folder.name().to_owned(),
        destination_mode: configuration.destination_mode,
        remember_visible_signature: configuration.remember_visible_signature,
        remember_activity: configuration.remember_activity,
        notify_new_version: configuration.notify_new_version,
        theme: configuration.theme,
        offers_the_original_folder:
            crate::documents::domain::document::the_original_folder_can_be_offered(),
        setup_wizard_seen: configuration.setup_wizard_seen(),
        consent_countdown: configuration.consent_countdown,
        show_welcome: configuration.show_welcome,
        honour_automatic_selection: configuration.honour_automatic_selection,
        allow_sha1: configuration.allow_sha1,
    }
}

/// La configuración viva con la carpeta destino recién concedida, y el nombre visible de esta (ADR-0011).
pub fn with_destination(
    live: &Configuration,
    folder: DestinationFolder,
) -> (Configuration, String) {
    let name = folder.name().to_owned();
    (
        Configuration {
            destination: Some(folder),
            ..live.clone()
        },
        name,
    )
}

/// Combina la configuración viva con los campos modificables desde la ventana.
pub fn merged(live: &Configuration, chosen: &Preferences) -> Configuration {
    Configuration {
        language: language_of(&chosen.language),
        destination: live.destination.clone(),
        destination_mode: chosen.destination_mode,
        remember_visible_signature: chosen.remember_visible_signature,
        remember_activity: chosen.remember_activity,
        notify_new_version: chosen.notify_new_version,
        theme: chosen.theme,
        setup_wizard_version_seen: if chosen.setup_wizard_seen {
            live.setup_wizard_version_seen.max(SETUP_WIZARD_VERSION)
        } else {
            live.setup_wizard_version_seen
        },
        consent_countdown: chosen.consent_countdown,
        show_welcome: chosen.show_welcome,
        honour_automatic_selection: chosen.honour_automatic_selection,
        allow_sha1: chosen.allow_sha1,
        google_client_id: live.google_client_id.clone(),
    }
}

#[cfg(test)]
mod tests;
