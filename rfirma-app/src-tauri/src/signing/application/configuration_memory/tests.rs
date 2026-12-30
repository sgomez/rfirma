use super::*;

#[test]
fn both_switches_start_on() {
    let configuration = Configuration::default();

    assert!(configuration.remember_visible_signature);
    assert!(configuration.remember_activity);
}

#[test]
fn notify_new_version_starts_on() {
    assert!(Configuration::default().notify_new_version);
}

#[test]
fn the_consent_countdown_starts_on() {
    assert!(Configuration::default().consent_countdown);
}

#[test]
fn the_welcome_starts_on() {
    assert!(Configuration::default().show_welcome);
}

#[test]
fn the_site_does_not_choose_the_certificate_alone_by_default() {
    assert!(!Configuration::default().honour_automatic_selection);
}

#[test]
fn sha1_is_not_allowed_by_default() {
    assert!(!Configuration::default().allow_sha1);
}

#[test]
fn a_configuration_saved_without_allow_sha1_reads_it_off() {
    let saved = r#"{"version": 1, "language": "es", "honour_automatic_selection": true}"#;

    let configuration: Configuration = serde_json::from_str(saved).expect("deberia leerse");

    assert!(!configuration.allow_sha1);
}

#[test]
fn the_setup_wizard_has_not_been_seen_by_default() {
    assert!(!Configuration::default().setup_wizard_seen());
}

#[test]
fn a_configuration_still_carrying_the_retired_trust_notice_field_reads_without_error() {
    let configuration: Configuration =
        serde_json::from_str(r#"{"trust_notice_seen": true}"#).expect("deberia leerse");

    assert!(
        !configuration.setup_wizard_seen(),
        "no hay migracion: el campo retirado no se traslada al nuevo"
    );
}

#[test]
fn without_choosing_the_theme_is_the_one_the_system_says() {
    assert_eq!(Configuration::default().theme, Theme::System);
}

#[test]
fn the_theme_is_persisted_in_lowercase() {
    let written = serde_json::to_value(Configuration {
        theme: Theme::Dark,
        ..Configuration::default()
    })
    .expect("deberia serializarse");

    assert_eq!(written["theme"], serde_json::json!("dark"));
}

#[test]
fn the_language_is_persisted_as_its_short_tag() {
    let written = serde_json::to_value(Configuration {
        language: Language::Basque,
        ..Configuration::default()
    })
    .expect("deberia serializarse");

    assert_eq!(written["language"], serde_json::json!("eu"));
}

#[test]
fn a_configuration_missing_a_field_takes_the_default_for_it() {
    let configuration: Configuration =
        serde_json::from_str(r#"{"language": "gl"}"#).expect("deberia leerse");

    assert_eq!(configuration.language, Language::Galician);
    assert!(configuration.remember_activity);
    assert!(configuration.notify_new_version);
    assert!(configuration.consent_countdown);
    assert!(configuration.show_welcome);
    assert!(!configuration.honour_automatic_selection);
}

#[test]
fn the_configuration_holds_no_path_to_the_rubric_the_user_chose() {
    let written = serde_json::to_value(Configuration::default()).expect("deberia serializarse");

    let fields: Vec<&str> = written
        .as_object()
        .expect("deberia ser un objeto")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        fields,
        vec![
            "allow_sha1",
            "consent_countdown",
            "destination",
            "destination_mode",
            "google_client_id",
            "honour_automatic_selection",
            "language",
            "notify_new_version",
            "remember_activity",
            "remember_visible_signature",
            "setup_wizard_version_seen",
            "show_welcome",
            "theme",
        ],
        "la rubrica es una copia en el almacen, nunca un campo con la ruta del original"
    );
}

#[test]
fn a_configuration_saved_before_the_destination_mode_lands_next_to_the_original() {
    let configuration: Configuration =
        serde_json::from_str(r#"{"destination": {"path": "/home/quien/Documentos"}}"#)
            .expect("deberia leerse");

    assert_eq!(
        configuration.destination_mode,
        DestinationMode::NextToTheOriginal
    );
}

#[test]
fn the_destination_mode_survives_writing_and_reading_back() {
    let configuration = Configuration {
        destination_mode: DestinationMode::InTheDestinationFolder,
        ..Configuration::default()
    };

    let written = serde_json::to_string(&configuration).expect("deberia escribirse");
    let read: Configuration = serde_json::from_str(&written).expect("deberia leerse");

    assert_eq!(
        read.destination_mode,
        DestinationMode::InTheDestinationFolder
    );
}
