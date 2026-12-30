use super::{language_of, merged, shown, with_destination, Preferences};
use crate::documents::domain::destination::DestinationMode;
use crate::signing::application::configuration_memory::{
    Configuration, Theme, SETUP_WIZARD_VERSION,
};
use crate::signing::application::tests::a_memory;
use crate::signing::domain::Language;

#[test]
fn the_configuration_carries_whether_the_original_folder_can_be_offered() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");

    let view = shown(&Configuration::default(), home.path());

    assert_eq!(
        view.offers_the_original_folder,
        !std::path::Path::new("/.flatpak-info").exists()
    );
}

#[test]
fn what_was_chosen_lands_on_the_disk_and_on_the_live_copy() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let chosen = Preferences {
        language: "en".to_owned(),
        destination: "Documentos".to_owned(),
        destination_mode: DestinationMode::NextToTheOriginal,
        remember_visible_signature: false,
        remember_activity: true,
        notify_new_version: true,
        theme: Theme::Dark,
        offers_the_original_folder: false,
        setup_wizard_seen: false,
        consent_countdown: true,
        show_welcome: true,
        honour_automatic_selection: false,
        allow_sha1: false,
    };

    memory
        .remember_configuration(&merged(&memory.configuration(), &chosen))
        .expect("deberia guardarse");

    assert_eq!(memory.configuration().language, Language::English);
    assert_eq!(
        memory
            .stored_configuration()
            .expect("deberia leerse lo guardado")
            .value()
            .theme,
        Theme::Dark
    );
}

#[test]
fn forgetting_the_activity_keeps_the_settings() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let settings = Configuration {
        theme: Theme::Dark,
        ..Configuration::default()
    };
    memory
        .remember_configuration(&settings)
        .expect("deberia guardarse");
    memory
        .remember_state(
            &settings,
            &crate::signing::adapters::state::State {
                certificate: Some(crate::identity::domain::certificate::CertificateRef::new(
                    "/usr/lib/softhsm/libsofthsm2.so",
                    "rfirma-test",
                    "Certificado de pruebas",
                    vec![0x01],
                )),
                ..Default::default()
            },
        )
        .expect("deberia guardarse");

    memory.forget_activity().expect("deberia olvidarse");

    assert!(
        memory
            .state()
            .expect("deberia leerse")
            .value()
            .certificate
            .is_none(),
        "lo acumulado se olvida"
    );
    assert_eq!(
        memory
            .stored_configuration()
            .expect("deberia leerse")
            .value()
            .theme,
        Theme::Dark,
        "los ajustes no los toca"
    );
}

#[test]
fn the_configuration_shows_the_destination_folder_by_its_name() {
    let view = shown(
        &Configuration::default(),
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert_eq!(view.destination, "Documentos");
    assert!(!view.destination.contains('/'));
}

#[test]
fn choosing_the_destination_folder_mode_from_the_window_changes_where_the_next_signature_lands() {
    let live = Configuration {
        destination_mode: DestinationMode::NextToTheOriginal,
        ..Configuration::default()
    };
    let chosen = Preferences {
        destination_mode: DestinationMode::InTheDestinationFolder,
        ..shown(&live, std::path::Path::new("/home/quien/Documentos"))
    };

    let next = merged(&live, &chosen);

    assert_eq!(
        next.destination_mode,
        DestinationMode::InTheDestinationFolder
    );
}

#[test]
fn writing_the_configuration_never_moves_the_destination_folder() {
    let live = Configuration {
        destination: Some(
            crate::documents::domain::destination::DestinationFolder::at(
                "/home/quien/Documentos/Firmados",
            ),
        ),
        ..Configuration::default()
    };
    let chosen = Preferences {
        language: "en".to_owned(),
        destination: "Otra".to_owned(),
        destination_mode: DestinationMode::NextToTheOriginal,
        remember_visible_signature: false,
        remember_activity: true,
        notify_new_version: true,
        theme: Theme::Dark,
        offers_the_original_folder: false,
        setup_wizard_seen: false,
        consent_countdown: true,
        show_welcome: true,
        honour_automatic_selection: false,
        allow_sha1: false,
    };

    let next = merged(&live, &chosen);

    assert_eq!(
        next.destination, live.destination,
        "el destino no lo elige la ventana"
    );
    assert_eq!(next.language, Language::English);
    assert!(!next.remember_visible_signature);
    assert_eq!(next.theme, Theme::Dark);
}

#[test]
fn turning_the_automatic_selection_on_survives_the_round_trip_to_the_window() {
    let configuration = Configuration {
        honour_automatic_selection: true,
        ..Configuration::default()
    };
    let view = shown(
        &configuration,
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert!(merged(&configuration, &view).honour_automatic_selection);
}

#[test]
fn allowing_sha1_survives_the_round_trip_to_the_window() {
    let configuration = Configuration {
        allow_sha1: true,
        ..Configuration::default()
    };
    let view = shown(
        &configuration,
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert!(merged(&configuration, &view).allow_sha1);
}

#[test]
fn turning_the_consent_countdown_off_survives_the_round_trip_to_the_window() {
    let configuration = Configuration {
        consent_countdown: false,
        ..Configuration::default()
    };
    let view = shown(
        &configuration,
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert!(!merged(&configuration, &view).consent_countdown);
}

#[test]
fn turning_the_welcome_off_survives_the_round_trip_to_the_window() {
    let configuration = Configuration {
        show_welcome: false,
        ..Configuration::default()
    };
    let view = shown(
        &configuration,
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert!(!merged(&configuration, &view).show_welcome);
}

#[test]
fn the_theme_survives_the_round_trip_to_the_window() {
    for theme in [Theme::System, Theme::Light, Theme::Dark] {
        let configuration = Configuration {
            theme,
            ..Configuration::default()
        };
        let view = shown(
            &configuration,
            std::path::Path::new("/home/quien/Documentos"),
        );

        assert_eq!(merged(&configuration, &view).theme, theme);
    }
}

#[test]
fn the_language_of_the_window_picks_the_labels_of_the_box() {
    assert_eq!(language_of("ca"), Language::Catalan);
    assert_eq!(language_of("en"), Language::English);
    assert_eq!(language_of("de"), Language::Spanish);
    assert_eq!(language_of("va"), Language::Spanish);
}

#[test]
fn the_chosen_folder_is_remembered_and_comes_back_by_its_name() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());

    let (next, name) = with_destination(
        &memory.configuration(),
        crate::documents::domain::destination::DestinationFolder::at(
            "/run/user/1000/doc/1e8b/Firmados",
        ),
    );
    memory
        .remember_configuration(&next)
        .expect("deberia guardarse");

    assert_eq!(name, "Firmados");
    assert!(!name.contains('/'), "la ruta no cruza");
    assert_eq!(
        memory.configuration().destination,
        Some(
            crate::documents::domain::destination::DestinationFolder::at(
                "/run/user/1000/doc/1e8b/Firmados"
            )
        ),
        "la copia viva se entera en el mismo paso"
    );
}

#[test]
fn choosing_a_folder_leaves_the_other_settings_alone() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    memory
        .remember_configuration(&Configuration {
            language: Language::English,
            theme: Theme::Dark,
            remember_activity: false,
            ..Configuration::default()
        })
        .expect("deberia guardarse");

    let (next, _) = with_destination(
        &memory.configuration(),
        crate::documents::domain::destination::DestinationFolder::at("/tmp/Firmados"),
    );
    memory
        .remember_configuration(&next)
        .expect("deberia guardarse");

    let after = memory.configuration();
    assert_eq!(after.language, Language::English);
    assert_eq!(after.theme, Theme::Dark);
    assert!(!after.remember_activity);
}

#[test]
fn the_destination_mode_survives_the_round_trip_to_the_window() {
    let configuration = Configuration {
        destination_mode: DestinationMode::InTheDestinationFolder,
        ..Configuration::default()
    };
    let view = shown(
        &configuration,
        std::path::Path::new("/home/quien/Documentos"),
    );

    assert_eq!(
        merged(&configuration, &view).destination_mode,
        DestinationMode::InTheDestinationFolder
    );
}

fn read(stored: &str) -> Configuration {
    serde_json::from_str(stored).expect("deberia leerse")
}

fn wizard_seen_in(configuration: &Configuration) -> bool {
    shown(
        configuration,
        std::path::Path::new("/home/quien/Documentos"),
    )
    .setup_wizard_seen
}

#[test]
fn the_current_setup_wizard_is_the_second_one() {
    assert_eq!(SETUP_WIZARD_VERSION, 2);
}

#[test]
fn a_configuration_that_saw_the_first_setup_wizard_asks_for_the_current_one() {
    assert!(!wizard_seen_in(&read(r#"{"setup_wizard_seen": true}"#)));
}

#[test]
fn a_configuration_that_never_saw_the_setup_wizard_asks_for_it() {
    assert!(!wizard_seen_in(&read(r#"{"setup_wizard_seen": false}"#)));
    assert!(!wizard_seen_in(&read("{}")));
}

#[test]
fn a_configuration_that_saw_the_current_setup_wizard_does_not_ask_for_it() {
    let stored = format!(r#"{{"setup_wizard_version_seen": {SETUP_WIZARD_VERSION}}}"#);

    assert!(wizard_seen_in(&read(&stored)));
}

#[test]
fn marking_the_setup_wizard_seen_from_the_window_survives_the_disk() {
    let live = read(r#"{"setup_wizard_seen": true}"#);
    let chosen = Preferences {
        setup_wizard_seen: true,
        ..shown(&live, std::path::Path::new("/home/quien/Documentos"))
    };

    let written = serde_json::to_string(&merged(&live, &chosen)).expect("deberia escribirse");

    assert!(wizard_seen_in(&read(&written)));
}

#[test]
fn saving_from_the_window_before_finishing_the_setup_wizard_keeps_asking_for_it() {
    let live = read(r#"{"setup_wizard_seen": true}"#);
    let view = shown(&live, std::path::Path::new("/home/quien/Documentos"));

    assert!(!wizard_seen_in(&merged(&live, &view)));
}

#[test]
fn saving_the_preferences_keeps_the_own_google_client() {
    let live = Configuration {
        google_client_id: Some("1111-propio".to_owned()),
        ..Configuration::default()
    };

    let next = merged(&live, &shown(&live, std::path::Path::new("/documentos")));

    assert_eq!(next.google_client_id, live.google_client_id);
}
