//! Nada de lo que construye un paquete de rFirma activa la feature `rades`, que es solo de desarrollo.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

const ALL_FEATURES: &str = "--all-features";
const MANIFEST_PATH: &str = "rfirma-app/src-tauri/Cargo.toml";
const PACKAGING_PATHS: [&str; 7] = [
    "justfile",
    ".github",
    "packaging",
    "scripts",
    "package.json",
    "rfirma-app/package.json",
    "rfirma-app/src-tauri/tauri*.json",
];

fn names_rades(word: &str) -> bool {
    let is_a_source_path = word.contains("src/");
    !is_a_source_path
        && word
            .split(|c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c)))
            .any(|name| name == "rades" || name == "-Frades")
}

/// Las líneas lógicas: palabras con su número de línea, unidas por `\` y sin comentarios.
fn logical_lines(text: &str) -> Vec<Vec<(usize, &str)>> {
    let mut lines = Vec::new();
    let mut words = Vec::new();
    for (number, line) in (1..).zip(text.lines().map(str::trim)) {
        if !(line.starts_with('#') || line.starts_with("//")) {
            let code = line.split_whitespace().take_while(|w| !w.starts_with('#'));
            words.extend(code.filter(|w| *w != "\\").map(|word| (number, word)));
        }
        if !line.ends_with('\\') {
            lines.push(std::mem::take(&mut words));
        }
    }
    lines.push(words);
    lines
}

/// Una orden que no construye un paquete: lint, pruebas o el candidato de la suite de conformidad.
fn builds_no_package(command: &[(usize, &str)]) -> bool {
    let mut words = command.iter().map(|(_, word)| *word);
    if words.clone().any(|word| word == "conformance-candidate") {
        return true;
    }
    words.any(|word| word == "cargo")
        && words
            .find(|word| !word.starts_with(['+', '-']))
            .is_some_and(|sub| ["clippy", "test", "nextest", "llvm-cov"].contains(&sub))
}

/// La receta del `justfile` que abre una línea; `Some("")` si la línea cierra la anterior.
fn recipe_opened_by(line: &str) -> Option<&str> {
    if line.is_empty() || line.starts_with([' ', '\t', '#', '[']) {
        return None;
    }
    if line.contains(":=") || !line.contains(':') {
        return Some("");
    }
    line.trim_start_matches('@').split([' ', ':']).next()
}

/// Los números de las líneas de la receta `dev` de un `justfile`.
fn development_recipe_lines(path: &str, text: &str) -> BTreeSet<usize> {
    let mut recipe = "";
    let mut numbers = BTreeSet::new();
    for (number, line) in (1..).zip(text.lines()) {
        recipe = recipe_opened_by(line).unwrap_or(recipe);
        if path == "justfile" && recipe == "dev" {
            numbers.insert(number);
        }
    }
    numbers
}

/// Las líneas de un fichero que construye un paquete y activan `rades`.
fn activations(path: &str, text: &str) -> Vec<String> {
    let development = development_recipe_lines(path, text);
    let mut numbers = BTreeSet::new();
    for line in logical_lines(text) {
        for command in line.split(|(_, word)| ["&&", "||", ";", "|"].contains(word)) {
            if builds_no_package(command) {
                continue;
            }
            for &(number, word) in command {
                let activates = word.contains(ALL_FEATURES) || names_rades(word);
                if activates && !development.contains(&number) {
                    numbers.insert(number);
                }
            }
        }
    }
    let lines: Vec<&str> = text.lines().collect();
    numbers
        .into_iter()
        .map(|number| format!("{path}:{number}: {}", lines[number - 1].trim()))
        .collect()
}

/// Las líneas de `Cargo.toml` que meten `rades` en un paquete sin que nadie la pida.
fn manifest_activations(manifest: &str) -> Vec<String> {
    let mut section = "";
    let mut feature = "";
    let mut offences = Vec::new();
    let mut table_without_optional = None;
    for (number, line) in (1..).zip(manifest.lines().map(str::trim)) {
        if line.starts_with('#') {
            continue;
        }
        let offence = |why: &str| format!("{MANIFEST_PATH}:{number}: {why}: {line}");
        if line.starts_with('[') && line.ends_with(']') {
            offences.extend(table_without_optional.take());
            section = line;
            if is_shipped_dependencies(section, ".rades]") {
                table_without_optional = Some(offence("la dependencia no es opcional"));
            }
        } else if section == "[features]" {
            let (key, values) = line.split_once('=').unwrap_or((feature, line));
            feature = key.trim();
            let enables = values.split('"').skip(1).step_by(2).any(|value| {
                value == "rades" || value == "dep:rades" || value.starts_with("rades/")
            });
            if enables && feature != "rades" {
                offences.push(offence("otra feature activa `rades`"));
            }
        } else if line.replace(' ', "").contains("optional=true") {
            table_without_optional = None;
        } else if is_shipped_dependencies(section, "dependencies]")
            && line.split(['=', '.']).next().map(str::trim) == Some("rades")
        {
            offences.push(offence("la dependencia no es opcional"));
        }
    }
    offences.extend(table_without_optional);
    offences
}

fn is_shipped_dependencies(section: &str, ending: &str) -> bool {
    section.ends_with(ending)
        && section.contains("dependencies")
        && !section.contains("dev-dependencies")
}

fn is_built_into_a_package(path: &str) -> bool {
    !(path.ends_with(".md")
        || path.ends_with(".test.sh")
        || path.starts_with("scripts/tests/")
        || path.starts_with("packaging/repo/site/")
        || path == "packaging/flatpak/cargo-sources.json")
}

/// Los ficheros versionados que pueden construir un paquete; los binarios se saltan.
fn packaging_files(root: &Path) -> Vec<(String, String)> {
    let listing = Command::new("git")
        .args(["ls-files", "-z", "--"])
        .args(PACKAGING_PATHS)
        .current_dir(root)
        .output()
        .expect("git ls-files deberia arrancar");
    assert!(listing.status.success(), "git ls-files ha fallado");
    String::from_utf8(listing.stdout)
        .expect("rutas UTF-8")
        .split_terminator('\0')
        .filter(|path| is_built_into_a_package(path))
        .filter_map(|path| Some((path.to_owned(), fs::read_to_string(root.join(path)).ok()?)))
        .collect()
}

#[test]
fn no_package_of_the_tree_activates_rades() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = packaging_files(&root);
    assert!(
        files.iter().any(|(path, _)| path == "justfile"),
        "el listado no ha encontrado el justfile"
    );

    let manifest = fs::read_to_string(root.join(MANIFEST_PATH)).expect("Cargo.toml");
    let mut offences = manifest_activations(&manifest);
    offences.extend(
        files
            .iter()
            .flat_map(|(path, text)| activations(path, text)),
    );

    assert!(
        offences.is_empty(),
        "`rades` es solo de desarrollo y {} línea(s) la activan:\n  {}",
        offences.len(),
        offences.join("\n  ")
    );
}

#[test]
fn a_packaging_recipe_naming_the_feature_turns_red() {
    let justfile = "bundle: build-ts\n    pnpm exec tauri build --features rades\n";

    let offences = activations("justfile", justfile);
    assert_eq!(offences.len(), 1, "{offences:?}");
    assert!(offences[0].starts_with("justfile:2:"), "{offences:?}");
}

#[test]
fn every_way_of_naming_the_feature_turns_red() {
    for line in [
        "cargo build --release --features=custom-protocol,rades",
        "cargo build --release -Frades",
        "cargo build --features rfirma/rades",
        "\"features\": [\"rades\"]",
        "prod_features := \"--features custom-protocol,rades\"",
    ] {
        assert_eq!(activations("packaging/x", line).len(), 1, "{line}");
    }
}

#[test]
fn a_package_built_with_all_features_turns_red_at_its_own_line() {
    let manifest = "- |\n  cargo build --release \\\n      --all-features\n";

    let offences = activations("packaging/flatpak/x.yml", manifest);
    assert_eq!(offences.len(), 1, "{offences:?}");
    assert!(
        offences[0].starts_with("packaging/flatpak/x.yml:3:"),
        "{offences:?}"
    );
}

#[test]
fn the_development_recipe_may_name_the_feature() {
    let justfile = "dev *args: po-import\n    pnpm exec tauri dev --features rades -- {{ args }}\n";
    assert_eq!(activations("justfile", justfile), Vec::<String>::new());

    let other = "dev-fake-card:\n    pnpm exec tauri dev --features rades\n";
    assert_eq!(activations("justfile", other).len(), 1);
}

#[test]
fn clippy_tests_and_the_conformance_candidate_are_not_packaging() {
    for text in [
        "cargo clippy --workspace --all-targets --all-features -- -D warnings",
        "cd x \\\n  && LIB=1 \\\n  cargo test --all-features \\\n  --test integration",
        "{{ cov_lock }} cargo llvm-cov nextest --all-features",
        "- run: just conformance-candidate rades",
        "# La feature rades no va en el paquete, ni --all-features.",
    ] {
        assert!(activations("packaging/x", text).is_empty(), "{text}");
    }
}

#[test]
fn the_path_to_the_adapter_modules_is_not_the_feature() {
    let justfile = "rades_allow := \"src/signing/application/rades\"\n";
    assert_eq!(activations("justfile", justfile), Vec::<String>::new());
}

#[test]
fn a_build_chained_after_a_test_still_turns_red() {
    let line = "cargo test --all-features && cargo build --release --all-features";
    assert_eq!(activations("packaging/x", line).len(), 1);
}

const MANIFEST: &str = "\
[features]
custom-protocol = [\"tauri/custom-protocol\"]
rades = [\"dep:rades\"]

[dependencies]
rades = { version = \"0.5\", optional = true }
";

#[test]
fn the_manifest_with_an_opt_in_feature_is_green() {
    assert_eq!(manifest_activations(MANIFEST), Vec::<String>::new());
}

#[test]
fn a_feature_that_enables_rades_by_itself_turns_red() {
    for (features, line) in [
        ("default = [\"rades\"]", 2),
        ("default = [\n    \"dep:rades\",\n]", 3),
        ("console = [\"rades/tsp\"]", 2),
    ] {
        let manifest = MANIFEST.replace("[features]\n", &format!("[features]\n{features}\n"));

        let offences = manifest_activations(&manifest);
        assert_eq!(offences.len(), 1, "{features}: {offences:?}");
        let place = format!("rfirma-app/src-tauri/Cargo.toml:{line}:");
        assert!(offences[0].starts_with(&place), "{offences:?}");
    }
}

#[test]
fn a_dependency_that_stops_being_optional_turns_red() {
    for (dependency, line) in [
        ("rades = \"0.5\"", 6),
        ("rades = { version = \"0.5\" }", 6),
        ("[dependencies.rades]\nversion = \"0.5\"", 6),
    ] {
        let manifest =
            MANIFEST.replace("rades = { version = \"0.5\", optional = true }", dependency);

        let offences = manifest_activations(&manifest);
        assert_eq!(offences.len(), 1, "{dependency}: {offences:?}");
        let place = format!("rfirma-app/src-tauri/Cargo.toml:{line}:");
        assert!(offences[0].starts_with(&place), "{offences:?}");
    }
    let table =
        "[target.x86_64-unknown-linux-gnu.dependencies.rades]\nversion = \"0.5\"\noptional = true";
    let manifest = MANIFEST.replace("rades = { version = \"0.5\", optional = true }", table);
    assert!(manifest_activations(&manifest).is_empty());
}
