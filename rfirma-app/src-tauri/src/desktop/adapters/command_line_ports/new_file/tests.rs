use super::*;

#[test]
fn a_missing_subfolder_is_created_and_the_file_lands_in_it() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("Contratos/2024/x-firmado.pdf");

    written(&path, b"firmado").expect("deberia escribirse");

    assert_eq!(std::fs::read(&path).expect("deberia estar"), b"firmado");
}
