//! Cada `.rs` de `tests/` cuelga del binario único o de una guarda declarada en `Cargo.toml` y en `structural-guards.sh`, porque cargo no lo descubre solo (ADR-0057).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const SINGLE_BINARY: &str = "integration";

const WHAT_TO_DO: &str = "\
Una prueba de integración es un fichero de tests/integration/ con su `mod` en main.rs; una guarda \
que solo lee el árbol, un `[[test]]` de Cargo.toml y una línea de scripts/structural-guards.sh.";

/// Los `.rs` de `tests/` por su ruta relativa a la crate, con su texto.
type Tree = BTreeMap<String, String>;

fn read_tree(crate_root: &Path, directory: &str, tree: &mut Tree) {
    for entry in fs::read_dir(crate_root.join(directory)).expect("la carpeta deberia leerse") {
        let entry = entry.expect("cada entrada deberia leerse");
        let name = entry.file_name().into_string().expect("nombre UTF-8");
        let path = format!("{directory}/{name}");
        if entry.path().is_dir() {
            read_tree(crate_root, &path, tree);
        } else if name.ends_with(".rs") {
            let text = fs::read_to_string(entry.path())
                .unwrap_or_else(|error| panic!("deberia leerse {path}: {error}"));
            tree.insert(path, text);
        }
    }
}

/// Los nombres de los destinos `[[test]]` de un `Cargo.toml`.
fn declared_targets(manifest: &str) -> BTreeSet<String> {
    let mut section = "";
    let mut targets = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if section == "[[test]]" {
            let name = line
                .strip_prefix("name = \"")
                .and_then(|rest| rest.strip_suffix('"'));
            targets.extend(name.map(str::to_owned));
        }
    }
    targets
}

/// Las guardas de la lista `guards=(…)` de `structural-guards.sh`.
fn standalone_guards(script: &str) -> BTreeSet<String> {
    script
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "guards=(")
        .skip(1)
        .take_while(|line| *line != ")")
        .map(str::to_owned)
        .collect()
}

fn declared_module(line: &str) -> Option<&str> {
    let declaration = line.strip_suffix(';')?;
    let (visibility, name) = declaration.rsplit_once("mod ")?;
    (visibility.is_empty() || visibility.starts_with("pub")).then_some(name)
}

/// Los ficheros a los que puede apuntar cada `mod …;` de un módulo.
fn module_files(path: &str, text: &str, is_crate_root: bool) -> Vec<String> {
    let directory = path.rsplit_once('/').map_or("", |(directory, _)| directory);
    let children = if is_crate_root || path.ends_with("/mod.rs") {
        directory
    } else {
        path.trim_end_matches(".rs")
    };

    let mut files = Vec::new();
    let mut explicit_path = None;
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#[path = \"") {
            explicit_path = rest.strip_suffix("\"]");
        } else if let Some(name) = declared_module(line) {
            match explicit_path.take() {
                Some(relative) => files.push(format!("{directory}/{relative}")),
                None => files.extend([
                    format!("{children}/{name}.rs"),
                    format!("{children}/{name}/mod.rs"),
                ]),
            }
        }
    }
    files
}

/// Los ficheros del árbol que cuelgan de los destinos declarados.
fn compiled_files(targets: &BTreeSet<String>, tree: &Tree) -> BTreeSet<String> {
    let mut pending: Vec<(String, bool)> = targets
        .iter()
        .flat_map(|name| [format!("tests/{name}.rs"), format!("tests/{name}/main.rs")])
        .map(|root| (root, true))
        .collect();
    let mut compiled = BTreeSet::new();
    while let Some((path, is_crate_root)) = pending.pop() {
        let Some(text) = tree.get(&path) else {
            continue;
        };
        let modules = module_files(&path, text, is_crate_root);
        if compiled.insert(path) {
            pending.extend(modules.into_iter().map(|module| (module, false)));
        }
    }
    compiled
}

fn problems(manifest: &str, guards_script: &str, tree: &Tree) -> Vec<String> {
    let targets = declared_targets(manifest);
    let guards = standalone_guards(guards_script);
    let compiled = compiled_files(&targets, tree);

    let mut problems = Vec::new();
    if !manifest
        .lines()
        .any(|line| line.trim() == "autotests = false")
    {
        problems.push("Cargo.toml no lleva `autotests = false`".to_owned());
    }
    for path in tree.keys().filter(|path| !compiled.contains(*path)) {
        problems.push(format!("{path} no cuelga de ningún destino declarado"));
    }
    for target in targets.difference(&guards) {
        if target != SINGLE_BINARY {
            problems.push(format!(
                "`{target}` es un `[[test]]` y no está en structural-guards.sh"
            ));
        }
    }
    for guard in guards.difference(&targets) {
        problems.push(format!(
            "`{guard}` está en structural-guards.sh y no es un `[[test]]`"
        ));
    }
    problems
}

#[test]
fn every_test_file_of_the_crate_is_registered() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = fs::read_to_string(crate_root.join("Cargo.toml")).expect("Cargo.toml");
    let guards_script = fs::read_to_string(crate_root.join("../../scripts/structural-guards.sh"))
        .expect("structural-guards.sh");
    let mut tree = Tree::new();
    read_tree(crate_root, "tests", &mut tree);

    let problems = problems(&manifest, &guards_script, &tree);
    assert!(
        problems.is_empty(),
        "hay pruebas de integración sin dar de alta:\n  {}\n\n{WHAT_TO_DO}",
        problems.join("\n  ")
    );
}

const MANIFEST: &str = "\
[package]
name = \"rfirma\"
autotests = false

[[bin]]
name = \"rfirma\"

[[test]]
name = \"integration\"

[[test]]
name = \"small_guard\"
";
const GUARDS_SCRIPT: &str = "guards=(\n    small_guard\n)\n";

fn registered_tree() -> Tree {
    [
        (
            "tests/integration/main.rs",
            "mod support;\n\n#[cfg(feature = \"rounds\")]\nmod rounds;\n",
        ),
        ("tests/integration/support/mod.rs", "pub mod bench;\n"),
        ("tests/integration/support/bench.rs", ""),
        ("tests/integration/rounds.rs", "mod own;\n"),
        ("tests/integration/rounds/own.rs", ""),
        (
            "tests/small_guard.rs",
            "#[allow(dead_code)]\n#[path = \"small_guard/support.rs\"]\nmod support;\n",
        ),
        ("tests/small_guard/support.rs", ""),
    ]
    .map(|(path, text)| (path.to_owned(), text.to_owned()))
    .into()
}

#[test]
fn a_registered_tree_has_no_problems() {
    assert_eq!(
        problems(MANIFEST, GUARDS_SCRIPT, &registered_tree()),
        Vec::<String>::new()
    );
}

#[test]
fn a_loose_test_file_turns_red_wherever_it_is() {
    for loose in [
        "tests/loose.rs",
        "tests/loose/main.rs",
        "tests/integration/loose.rs",
        "tests/integration/rounds/loose.rs",
    ] {
        let mut tree = registered_tree();
        tree.insert(loose.to_owned(), String::new());

        let problems = problems(MANIFEST, GUARDS_SCRIPT, &tree);
        assert_eq!(problems.len(), 1, "{loose}: {problems:?}");
        assert!(problems[0].contains(loose), "{problems:?}");
    }
}

#[test]
fn a_loose_test_file_turns_green_once_registered() {
    let mut tree = registered_tree();
    tree.insert("tests/integration/loose.rs".to_owned(), String::new());
    assert_eq!(problems(MANIFEST, GUARDS_SCRIPT, &tree).len(), 1);

    let entry_point = tree.get_mut("tests/integration/main.rs").unwrap();
    entry_point.push_str("mod loose;\n");
    assert!(problems(MANIFEST, GUARDS_SCRIPT, &tree).is_empty());
}

#[test]
fn a_commented_out_mod_registers_nothing() {
    let mut tree = registered_tree();
    tree.insert("tests/integration/loose.rs".to_owned(), String::new());
    let entry_point = tree.get_mut("tests/integration/main.rs").unwrap();
    entry_point.push_str("// mod loose;\n");

    assert_eq!(problems(MANIFEST, GUARDS_SCRIPT, &tree).len(), 1);
}

#[test]
fn a_second_binary_that_is_not_a_guard_turns_red() {
    let manifest = format!("{MANIFEST}\n[[test]]\nname = \"second\"\n");
    let mut tree = registered_tree();
    tree.insert("tests/second.rs".to_owned(), String::new());

    let problems = problems(&manifest, GUARDS_SCRIPT, &tree);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("second"), "{problems:?}");
}

#[test]
fn a_guard_of_the_script_that_cargo_does_not_run_turns_red() {
    let script = "guards=(\n    small_guard\n    forgotten\n)\n";

    let problems = problems(MANIFEST, script, &registered_tree());
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("forgotten"), "{problems:?}");
}

#[test]
fn letting_cargo_discover_the_tests_again_turns_red() {
    let manifest = MANIFEST.replace("autotests = false\n", "");

    let problems = problems(&manifest, GUARDS_SCRIPT, &registered_tree());
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("autotests"), "{problems:?}");
}
