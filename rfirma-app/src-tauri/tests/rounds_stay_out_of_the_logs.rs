//! Lo que abre una ronda, los nombres y las URL no llegan a la salida del proceso ni al informe de problema (ADR-0054, ADR-0056).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ID: &str = "1aB_cD-eF0123456789abcdefghijklmno";
const KEY: &str = "AAECAwQFBgcICQoLDA0ODw";

/// Lo que dejaría rastro: imprimir, registrar o entrar en pánico con un valor dentro.
const WHAT_LEAVES_A_TRACE: [&str; 11] = [
    "println!",
    "eprintln!",
    "print!",
    "eprint!",
    "dbg!",
    "write_all",
    "log::",
    "tracing::",
    "panic!",
    ".expect(",
    ".unwrap()",
];

fn source_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn production_files_under(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("la carpeta existe") {
        let path = entry.expect("se lee").path();
        if path.is_dir() {
            found.extend(production_files_under(&path));
        } else if path.extension().is_some_and(|kind| kind == "rs") && !path.ends_with("tests.rs") {
            let source = std::fs::read_to_string(&path).expect("se lee");
            found.push((path, source));
        }
    }
    found
}

fn traces_in(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter(|line| {
            let line = line.replace("catalog::", "").replace("dialog::", "");
            WHAT_LEAVES_A_TRACE.iter().any(|trace| line.contains(trace))
        })
        .collect()
}

/// Los `struct` que se dejan enseñar con `{:?}` y llevan un campo que no debe salir.
fn talkative_types_in(source: &str) -> Vec<&str> {
    const PRIVATE_FIELDS: [&str; 6] = [
        "upload_url:",
        "document_name:",
        "signers:",
        "invitation:",
        "nonce:",
        "text:",
    ];
    source
        .split("#[derive(")
        .skip(1)
        .filter(|declaration| {
            let (derived, rest) = declaration.split_once(")]").unwrap_or_default();
            let body = rest.split("\n}").next().unwrap_or_default();
            derived.contains("Debug") && PRIVATE_FIELDS.iter().any(|field| body.contains(field))
        })
        .collect()
}

#[test]
fn nothing_in_rounds_writes_to_a_log() {
    let files = production_files_under(&source_folder().join("rounds"));
    assert!(files.len() > 15, "la guarda no ve el contexto");

    for (path, source) in files {
        let traces = traces_in(&source);
        assert!(traces.is_empty(), "{}: {traces:?}", path.display());
        let talkative = talkative_types_in(&source);
        assert!(talkative.is_empty(), "{}: {talkative:?}", path.display());
    }
}

#[test]
fn the_guard_sees_what_it_looks_for() {
    assert_eq!(
        traces_in("    eprintln!(\"{link}\");\n// eprintln! no\n"),
        ["eprintln!(\"{link}\");"]
    );
    assert_eq!(traces_in("catalog::translated(log::info!(a))").len(), 1);
    assert!(traces_in("use crate::signing::domain::catalog::translated;").is_empty());
    assert!(traces_in("use tauri_plugin_dialog::DialogExt;").is_empty());
    assert_eq!(
        talkative_types_in("#[derive(Clone, Debug)]\npub struct A {\n    upload_url: String,\n}\n")
            .len(),
        1
    );
}

#[test]
fn the_problem_report_knows_nothing_about_rounds() {
    for (path, source) in production_files_under(&source_folder().join("desktop")) {
        let relative = path.to_string_lossy().into_owned();
        if relative.contains("debug") {
            assert!(!source.contains("rounds"), "{relative}");
        }
    }
}

#[test]
fn a_link_on_the_command_line_opens_nothing_and_is_not_repeated() {
    let home = tempfile::tempdir().expect("hay directorio temporal");

    let done = Command::new(env!("CARGO_BIN_EXE_rfirma"))
        .arg(format!("rfirma://ronda/{ID}#{KEY}"))
        .stdin(Stdio::null())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", home.path())
        .output()
        .expect("rfirma arranca");

    let said = [done.stdout, done.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(said.contains("no se abre nada"), "{said}");
    assert!(!said.contains(ID) && !said.contains(KEY), "{said}");
}
