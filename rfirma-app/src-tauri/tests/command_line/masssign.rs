//! `masssign` contra el token `rfirma-test`: los firmados junto a cada original con un solo PIN, el fallo de escritura y la línea con contador.

use super::*;

struct Batch {
    _home: tempfile::TempDir,
    folder: PathBuf,
    roots: Roots,
}

fn a_batch_of(names: &[&str]) -> Batch {
    let (home, _installed_alias) = a_home_with_an_installed_certificate();
    let folder = home.path().join("contratos");
    std::fs::create_dir(&folder).expect("la carpeta deberia crearse");
    for name in names {
        std::fs::write(folder.join(name), a_one_page_pdf()).expect("el PDF deberia escribirse");
    }
    let roots = the_roots_under(home.path());
    Batch {
        _home: home,
        folder,
        roots,
    }
}

fn masssigned_on_the_card(
    roots: &Roots,
    inputs: &[PathBuf],
    terminal: &ScriptedTerminal,
) -> Outcome {
    let store = format!("pkcs11:{}", the_card_module().display());
    let mut words = vec!["masssign".to_owned()];
    for input in inputs {
        words.push("-i".to_owned());
        words.push(input.to_str().expect("ruta UTF-8").to_owned());
    }
    words.extend(
        ["-alias", CARD_ACTIVE, "-store", &store, "-json"]
            .into_iter()
            .map(str::to_owned),
    );
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let _token = the_token_alone();
    attended_with_the_roots(&words, roots, terminal)
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("la carpeta deberia leerse")
        .map(|entry| {
            entry
                .expect("la entrada deberia leerse")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn masssign_signs_two_pdfs_beside_their_originals_with_a_single_pin() {
    let batch = a_batch_of(&["a.pdf", "b.pdf"]);
    std::fs::write(batch.folder.join("b-firmado.pdf"), b"de antes").expect("deberia escribirse");
    let terminal = ScriptedTerminal::typing(&[KIT_PASSWORD]);

    let outcome = masssigned_on_the_card(
        &batch.roots,
        &[batch.folder.join("a.pdf"), batch.folder.join("b.pdf")],
        &terminal,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{:?}", outcome.stderr);
    assert_eq!(terminal.retries_asked(), vec![false], "un solo PIN");
    for signed in ["a-firmado.pdf", "b-firmado-2.pdf"] {
        let bytes = std::fs::read(batch.folder.join(signed)).expect("el firmado deberia estar");
        assert_eq!(
            verdict_of(&batch.roots, &bytes),
            SignatureVerdict::Valid,
            "{signed}"
        );
    }
    assert_eq!(
        std::fs::read(batch.folder.join("b-firmado.pdf")).expect("deberia seguir"),
        b"de antes"
    );
    let result = schema::conforming_json("masssign", &outcome.stdout);
    assert_eq!(
        result["documents"][1]["output"],
        batch
            .folder
            .join("b-firmado-2.pdf")
            .to_str()
            .expect("UTF-8")
    );
    let reported = terminal.lines_reported();
    assert_eq!(reported.len(), 2, "{reported:?}");
    assert!(reported[0].starts_with("[1/2] a.pdf → "), "{reported:?}");
    assert!(reported[1].starts_with("[2/2] b.pdf → "), "{reported:?}");
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn masssign_with_an_incorrect_pin_signs_nothing_and_exits_with_1_without_json() {
    let batch = a_batch_of(&["a.pdf", "b.pdf"]);
    let terminal = ScriptedTerminal::typing(&["0000"]);

    let outcome = masssigned_on_the_card(
        &batch.roots,
        &[batch.folder.join("a.pdf"), batch.folder.join("b.pdf")],
        &terminal,
    );

    assert_eq!(outcome.exit_code, FAILED, "{:?}", outcome.stderr);
    assert_eq!(terminal.retries_asked(), vec![false], "sin reintento");
    assert!(outcome.stdout.is_empty());
    assert_eq!(names_in(&batch.folder), vec!["a.pdf", "b.pdf"]);
    assert_eq!(batch.roots.identity.remembered_certificate(), None);
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_write_that_fails_leaves_neither_temporary_nor_signed_file_and_the_batch_goes_on() {
    let batch = a_batch_of(&["b.pdf"]);
    let locked = batch.folder.join("cerrada");
    std::fs::create_dir(&locked).expect("la carpeta deberia crearse");
    std::fs::write(locked.join("a.pdf"), a_one_page_pdf()).expect("el PDF deberia escribirse");
    let set_read_only = |read_only: bool| {
        let mut permissions = std::fs::metadata(&locked)
            .expect("deberia leerse")
            .permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(&locked, permissions).expect("deberia cambiarse");
    };
    set_read_only(true);
    let terminal = ScriptedTerminal::typing(&[KIT_PASSWORD]);

    let outcome = masssigned_on_the_card(
        &batch.roots,
        &[locked.join("a.pdf"), batch.folder.join("b.pdf")],
        &terminal,
    );
    let left_in_the_locked_folder = names_in(&locked);
    set_read_only(false);

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{:?}", outcome.stderr);
    assert_eq!(left_in_the_locked_folder, vec!["a.pdf"]);
    let result = schema::conforming_json("masssign", &outcome.stdout);
    assert_eq!(result["documents"][0]["failure"], "folderUnwritable");
    let signed = std::fs::read(batch.folder.join("b-firmado.pdf")).expect("b deberia firmarse");
    assert_eq!(verdict_of(&batch.roots, &signed), SignatureVerdict::Valid);
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn the_rfirma_binary_reports_each_document_with_its_counter_and_goes_on_after_a_failure() {
    let (home, _installed_alias) = a_home_with_an_installed_certificate();
    let folder = home.path().join("contratos");
    std::fs::create_dir(&folder).expect("la carpeta deberia crearse");
    for name in ["a.pdf", "b.pdf"] {
        std::fs::write(folder.join(name), b"%PDF-1.4 roto").expect("deberia escribirse");
    }
    std::fs::write(folder.join("notas.txt"), b"no es un PDF").expect("deberia escribirse");

    let mut rfirma = Command::new(env!("CARGO_BIN_EXE_rfirma"));
    if let Some(configuration) = the_softhsm_configuration() {
        rfirma.env("SOFTHSM2_CONF", configuration);
    }
    let finished = rfirma
        .arg("masssign")
        .args(["-i", "a.pdf", "-i", "notas.txt", "-i", "b.pdf"])
        .args(["--alias", CARD_ACTIVE, "--json"])
        .current_dir(&folder)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("RFIRMA_PKCS11_MODULE", the_card_module())
        .output()
        .expect("el binario rfirma deberia lanzarse");

    let stderr = String::from_utf8_lossy(&finished.stderr);
    assert_eq!(finished.status.code(), Some(PARTIALLY_SIGNED), "{stderr}");
    let counted: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with('['))
        .collect();
    assert_eq!(counted.len(), 2, "{stderr}");
    assert!(
        counted[0].starts_with("[1/2] a.pdf → sin firmar"),
        "{stderr}"
    );
    assert!(
        counted[1].starts_with("[2/2] b.pdf → sin firmar"),
        "{stderr}"
    );
    assert!(stderr.contains("1 fichero no es PDF"), "{stderr}");
    let result = schema::conforming_json("masssign", &finished.stdout);
    assert_eq!(result["skipped"], 1);
    assert_eq!(names_in(&folder), vec!["a.pdf", "b.pdf", "notas.txt"]);
}
