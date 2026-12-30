use std::collections::BTreeSet;

use super::*;

#[test]
fn the_portal_path_never_crosses_to_the_window() {
    let crossings = crossings_from_a_portal_document();

    for crossing in &crossings {
        assert!(
            the_portal_path_inside(&crossing.json).is_none(),
            "«{}» ha cruzado con una ruta del portal dentro: {}",
            crossing.name,
            crossing.json
        );
    }
}

#[test]
fn every_output_type_is_either_built_from_a_document_or_declared_without_one() {
    let outputs = outputs();
    assert!(
        outputs.len() >= 12,
        "los tipos de salida no se han encontrado: {}",
        outputs.len()
    );

    let built: BTreeSet<&str> = crossings_from_a_portal_document()
        .iter()
        .map(|crossing| crossing.name)
        .collect();
    let without: BTreeSet<&str> = OUTPUTS_WITH_NO_DOCUMENT_BEHIND.into_iter().collect();

    for output in &outputs {
        assert!(
            built.contains(output.name) || without.contains(output.name),
            "«{}» ({}) no se construye desde un documento del portal ni esta declarado como \
             tipo sin documento detras: la guarda de rutas no lo mira; construyelo en \
             `crossings_from_a_portal_document` o, si detras no puede haber documento, \
             declaralo en `OUTPUTS_WITH_NO_DOCUMENT_BEHIND`",
            output.name,
            output.file
        );
    }

    let known: BTreeSet<&str> = outputs.iter().map(|output| output.name).collect();
    for name in built.iter().chain(without.iter()) {
        assert!(
            known.contains(name),
            "«{name}» ya no es un tipo de salida del registro: sobra de la guarda"
        );
    }
}

#[test]
fn every_type_a_command_names_is_in_the_registry() {
    let registered: BTreeSet<&str> = registry().iter().map(|crossing| crossing.name).collect();
    let signatures: Vec<(String, String)> = sources()
        .iter()
        .flat_map(|(_, source)| commands_of(source))
        .map(|(_, name, block)| {
            let signature = block
                .split_once("pub fn ")
                .and_then(|(_, after)| after.split_once('{'))
                .map(|(signature, _)| signature.to_owned())
                .unwrap_or_default();
            (name, signature)
        })
        .collect();
    assert!(signatures.len() >= 14, "el troceado de ordenes no las ve");

    for (name, signature) in &signatures {
        for ty in types_named_by(signature) {
            assert!(
                registered.contains(ty),
                "«{name}» cruza «{ty}» y no esta en el registro: declaralo con `crossing!`, \
                 que un `impl Serialize` a mano no cruza"
            );
        }
    }
}

#[test]
fn every_type_a_crossing_names_is_in_the_registry_and_every_lent_one_is_named() {
    let registry = registry();
    let registered: BTreeSet<&str> = registry.iter().map(|crossing| crossing.name).collect();
    assert_eq!(
        registered.len(),
        registry.len(),
        "un tipo esta registrado dos veces"
    );

    let mut named: BTreeSet<&str> = BTreeSet::new();
    for crossing in registry
        .iter()
        .filter(|crossing| crossing.lent_from.is_none())
    {
        for ty in crossing.referenced_types() {
            if NOT_OURS.contains(&ty) {
                continue;
            }
            assert!(
                registered.contains(ty),
                "«{}» nombra «{ty}» y el contrato no lo explica: declaralo con `crossing!` \
                 o, si es de otro modulo, prestalo con `crossing! {{ lent from … }}`",
                crossing.name
            );
            named.insert(ty);
        }
    }
    for lent in registry
        .iter()
        .filter(|crossing| crossing.lent_from.is_some())
    {
        assert!(
            named.contains(lent.name),
            "«{}» esta prestado y ningun tipo de cruce lo nombra: sobra",
            lent.name
        );
    }
}

#[test]
fn a_type_declared_in_a_test_sibling_does_not_count_as_a_crossing() {
    assert!(all_crossings()
        .iter()
        .any(|crossing| Path::new(crossing.file).ends_with("tests.rs")));
    assert!(registry()
        .iter()
        .all(|crossing| !Path::new(crossing.file).ends_with("tests.rs")));
}

#[test]
fn the_types_named_by_a_signature_leave_out_the_injected_state_and_the_standard_library() {
    assert_eq!(
        types_named_by(
            "record_recent(id: String, placement: Option<PlacementView>, root: State<'_, DocumentsRoot>, app: tauri::AppHandle) -> Result<RecentDocumentView, Failure>"
        ),
        ["Failure", "PlacementView", "RecentDocumentView"]
    );
}

#[test]
fn a_portal_path_buried_inside_a_field_is_a_leak() {
    let value = serde_json::json!({
        "name": "contrato.pdf",
        "failure": {
            "situation": "documentUnreadable",
            "detail": format!("no se ha podido leer {A_PORTAL_HANDLE}: no such file"),
        },
        "rows": [{ "id": "0f1e", "note": A_PORTAL_HANDLE }],
    });

    assert!(
        the_portal_path_inside(&value).is_some(),
        "una ruta del portal dentro de un campo es una fuga, este donde este"
    );
}

#[test]
fn a_home_path_inside_a_field_is_not_a_leak() {
    let value = serde_json::json!({
        "name": "contrato.pdf",
        "path": "/home/quien/Contratos/contrato.pdf",
        "socket": "/run/user/1000/keyring/pkcs11",
    });

    assert_eq!(
        the_portal_path_inside(&value),
        None,
        "solo la ruta del portal es una fuga: la real se enseña"
    );
}

#[test]
fn an_adapter_in_a_new_context_is_discovered_without_editing_any_list() {
    let tree = tempfile::tempdir().expect("deberia crearse un directorio temporal");
    for (relative, source) in [
        ("crossing/guards.rs", "pub struct NotThis;\n"),
        ("crossing/tests.rs", "pub struct NotThisEither;\n"),
        (
            "site/adapters/tauri.rs",
            "#[tauri::command]\npub fn two() {}\n",
        ),
        ("site/adapters/tauri/tests.rs", ""),
        ("site/adapters/views.rs", "pub struct AView;\n"),
        (
            "site/adapters/channel/server.rs",
            "pub struct NotThisEither;\n",
        ),
        ("site/domain/errand.rs", "pub struct NotAnAdapter;\n"),
        ("site/application/attend.rs", ""),
        ("memory/recents.rs", ""),
    ] {
        let path = tree.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("tiene carpeta")).expect("carpeta");
        std::fs::write(path, source).expect("fichero");
    }

    let found: Vec<String> = adapter_sources_under(tree.path())
        .into_iter()
        .map(|(relative, _)| relative)
        .collect();

    assert_eq!(found, ["site/adapters/tauri.rs", "site/adapters/views.rs"]);
}

#[test]
fn the_list_of_commands_is_closed_and_this_is_how_long_it_is() {
    let orders: usize = sources()
        .iter()
        .map(|(_, source)| production_half(source).matches("#[tauri::command").count())
        .sum();

    assert_eq!(orders, 101, "la lista de ordenes es cerrada a proposito");
}

#[test]
fn every_command_that_touches_the_portal_runs_off_the_main_thread() {
    for (file, command) in [
        ("rounds/adapters/tauri.rs", "pub fn save_round_document("),
        ("documents/adapters/tauri.rs", "pub fn open_document("),
        ("documents/adapters/tauri.rs", "pub fn read_document("),
        (
            "documents/adapters/tauri.rs",
            "pub fn choose_single_destination(",
        ),
        (
            "documents/adapters/tauri.rs",
            "pub fn open_signed_document(",
        ),
        ("documents/adapters/tauri.rs", "pub fn open_signed_folder("),
        (
            "documents/adapters/tauri.rs",
            "pub fn open_opened_document(",
        ),
        ("documents/adapters/tauri.rs", "pub fn open_opened_folder("),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn choose_mass_signing_files(",
        ),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn choose_mass_signing_folder(",
        ),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn choose_mass_signing_destination(",
        ),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn add_dropped_to_mass_signing(",
        ),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn sign_mass_signing(",
        ),
        (
            "signing/adapters/tauri_mass_signing.rs",
            "pub fn open_mass_signing_destination(",
        ),
        ("desktop/adapters/tauri.rs", "pub fn check_for_new_version("),
        (
            "desktop/adapters/tauri.rs",
            "pub fn open_external_destination(",
        ),
        ("rounds/adapters/tauri.rs", "pub fn create_round("),
        ("rounds/adapters/tauri.rs", "pub fn open_round_mail("),
    ] {
        let source = production_half(source_of(file));
        let declaration = source
            .find(command)
            .unwrap_or_else(|| panic!("no esta la orden «{command}»"));
        let before = &source[..declaration];
        assert!(
            before.ends_with("#[tauri::command(async)]\n"),
            "«{command}» tiene que ser #[tauri::command(async)]"
        );
    }

    let commands: Vec<_> = sources()
        .iter()
        .flat_map(|(_, source)| commands_of(production_half(source)))
        .collect();
    assert!(
        commands.len() >= 14,
        "el troceado de ordenes ha encontrado {}: si no las ve todas, no vigila nada",
        commands.len()
    );
    for (attribute, name, block) in commands {
        if !block.contains("blocking_") {
            continue;
        }
        assert_eq!(
            attribute.trim(),
            "#[tauri::command(async)]",
            "«{name}» llama a un blocking_* de un plugin desde el hilo del bucle de \
             eventos: tiene que ser #[tauri::command(async)] o la ventana se clava sin error"
        );
    }
}

#[test]
fn every_command_of_the_google_session_runs_off_the_main_thread() {
    let source = production_half(source_of("rounds/adapters/tauri.rs"));

    for command in [
        "pub fn read_google_session(",
        "pub fn sign_in_to_google(",
        "pub fn cancel_google_sign_in(",
        "pub fn sign_out_of_google(",
    ] {
        let declaration = source
            .find(command)
            .unwrap_or_else(|| panic!("no esta la orden «{command}»"));
        assert!(
            source[..declaration].ends_with("#[tauri::command(async)]\n"),
            "«{command}» tiene que ser #[tauri::command(async)]"
        );
    }
}

#[test]
fn every_command_of_the_site_errand_runs_off_the_main_thread() {
    let source = production_half(source_of("site/adapters/tauri.rs"));

    const OF_THE_ERRAND: [&str; 11] = [
        "pub fn close_site_window(",
        "pub fn site_identify(",
        "pub fn site_decline(",
        "pub fn install_local_ca(",
        "pub fn site_install_certificate(",
        "pub fn site_look_again(",
        "pub fn site_allow_sha1_once(",
        "pub fn site_mark_area(",
        "pub fn site_expand_window(",
        "pub fn site_open_with(",
        "pub fn site_prepare_invoice_view(",
    ];

    for command in OF_THE_ERRAND {
        let declaration = source
            .find(command)
            .unwrap_or_else(|| panic!("no esta la orden «{command}»"));
        assert!(
            source[..declaration].ends_with("#[tauri::command(async)]\n"),
            "«{command}» tiene que ser #[tauri::command(async)]"
        );
    }
}

#[test]
fn the_command_that_takes_the_pin_runs_off_the_main_thread() {
    let source = production_half(source_of("signing/adapters/tauri.rs"));
    let declaration = source
        .find("pub fn sign_with_pin(")
        .expect("no esta la orden «sign_with_pin»");

    assert!(
        source[..declaration].ends_with("#[tauri::command(async)]\n"),
        "«sign_with_pin» firma el lote remoto —dos viajes HTTPS bloqueantes y N firmas de \
         token—: tiene que ser #[tauri::command(async)] o la ventana se clava sin error"
    );
}

#[test]
fn listing_the_certificates_runs_off_the_main_thread() {
    let source = production_half(source_of("identity/adapters/tauri.rs"));
    let declaration = source
        .find("pub fn list_certificates(")
        .expect("no esta la orden «list_certificates»");

    assert!(
        source[..declaration].ends_with("#[tauri::command(async)]\n"),
        "«list_certificates» lee las tarjetas, segundos con un DNIe: tiene que ser \
         #[tauri::command(async)] o la ventana se queda en negro mientras lista"
    );
}

#[test]
fn the_pin_is_taken_by_a_single_command() {
    let takers: Vec<(&str, usize)> = sources()
        .iter()
        .map(|(file, source)| {
            let count = production_half(source).matches("pin: String").count();
            (file.as_str(), count)
        })
        .filter(|(_, count)| *count > 0)
        .collect();

    assert_eq!(
        takers,
        [("signing/adapters/tauri.rs", 1)],
        "el PIN entra por una sola orden, sign_with_pin; la ventana de -certgui lo pide con el \
         diálogo del sistema y no cruza la webview"
    );
}

#[test]
fn every_async_command_that_returns_a_result_is_answered_even_if_it_panics() {
    let unanswered: Vec<String> = sources()
        .iter()
        .flat_map(|(_, source)| left_unanswered_by_a_panic(production_half(source)))
        .collect();

    assert!(
        unanswered.is_empty(),
        "estas ordenes async no pasan por unless_it_panics, y un panico deja su llamada sin \
         respuesta: {unanswered:?}"
    );
}

#[test]
fn an_async_command_that_returns_a_result_outside_the_wrapper_is_caught() {
    let bait =
        "/// Cebo.\n#[tauri::command(async)]\npub fn bait(\n    site: State<'_, SiteRoot>,\n\
                ) -> Result<bool, Failure> {\n    Ok(true)\n}\n\n/// Envuelta.\n\
                #[tauri::command(async)]\npub fn wrapped() -> Result<(), Failure> {\n    \
                crate::crossing::unless_it_panics(|| Ok(()))\n}\n\n/// Sin Result.\n\
                #[tauri::command(async)]\npub fn bare() -> bool {\n    true\n}\n";

    assert_eq!(left_unanswered_by_a_panic(bait), ["bait"]);
    assert_eq!(returning_a_bare_value(bait), ["bare"]);
}

#[test]
fn no_async_command_returns_a_bare_value() {
    let bare: Vec<String> = sources()
        .iter()
        .flat_map(|(_, source)| returning_a_bare_value(production_half(source)))
        .collect();

    assert!(
        bare.is_empty(),
        "una orden async sin Result no puede rechazar ante un panico: devuelve Result y pasa por \
         unless_it_panics: {bare:?}"
    );
}

#[test]
fn every_command_the_site_window_calls_closes_the_errand_if_it_panics() {
    let sede =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/tauriSede.ts"))
            .expect("se lee la ventana de sede");
    let called: Vec<&str> = sede
        .split("invoke<")
        .skip(1)
        .filter_map(|call| call.split_once(">(\"")?.1.split_once('"'))
        .map(|(name, _)| name)
        .collect();
    let left_open: Vec<String> = sources()
        .iter()
        // La elección de certificado por terminal comparte ventana, pero no es un trámite de sede.
        .filter(|(file, _)| !file.ends_with("tauri_certgui.rs"))
        .flat_map(|(_, source)| left_open_by_a_panic(production_half(source)))
        .filter(|name| called.contains(&name.as_str()))
        .collect();

    assert!(
        left_open.is_empty(),
        "la ventana de sede llama a estas ordenes, y un panico en ellas no cierra el tramite: \
         {left_open:?}"
    );
}
