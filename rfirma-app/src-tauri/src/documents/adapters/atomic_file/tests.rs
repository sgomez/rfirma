use super::*;

#[test]
fn a_missing_subfolder_is_created_and_the_file_lands_in_it() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("Contratos/2024/x-firmado.pdf");

    written(&path, b"firmado").expect("deberia escribirse");

    assert_eq!(std::fs::read(&path).expect("deberia estar"), b"firmado");
}

mod on_unix;

fn leftovers_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .expect("la carpeta deberia leerse")
        .map(|entry| {
            entry
                .expect("entrada")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".rfirma-tmp"))
        .collect()
}

#[test]
fn replacing_an_existing_file_leaves_the_new_content_and_no_temporary() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("x-firmado.pdf");
    std::fs::write(&path, b"viejo").expect("deberia escribirse");

    replaced(&path, b"nuevo").expect("deberia reemplazarse");

    assert_eq!(std::fs::read(&path).expect("deberia estar"), b"nuevo");
    assert!(leftovers_in(root.path()).is_empty());
}

#[test]
fn replacing_where_nothing_was_creates_the_file() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("x-firmado.pdf");

    replaced(&path, b"nuevo").expect("deberia escribirse");

    assert_eq!(std::fs::read(&path).expect("deberia estar"), b"nuevo");
}

#[test]
fn a_failed_replace_keeps_what_was_there_and_leaves_no_temporary() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("ocupado");
    std::fs::create_dir(&path).expect("deberia crearse");
    std::fs::write(path.join("dentro"), b"intacto").expect("deberia escribirse");

    let refused = replaced(&path, b"nuevo");

    assert!(refused.is_err());
    assert_eq!(
        std::fs::read(path.join("dentro")).expect("deberia seguir"),
        b"intacto"
    );
    assert!(leftovers_in(root.path()).is_empty());
}

#[test]
fn a_bare_file_name_lives_in_the_current_folder() {
    assert_eq!(folder_of(Path::new("firmado.pdf")), Path::new("."));
    assert_eq!(folder_of(Path::new("a/firmado.pdf")), Path::new("a"));
}
