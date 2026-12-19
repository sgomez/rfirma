#![cfg(unix)]

use std::os::unix::fs::symlink;

use super::*;

#[test]
fn a_link_to_a_folder_is_not_walked_into_and_a_loop_ends() {
    let root = tempfile::tempdir().expect("temporal");
    std::fs::create_dir(root.path().join("2024")).expect("la subcarpeta deberia crearse");
    std::fs::write(root.path().join("2024/a.pdf"), b"%PDF").expect("deberia escribirse");
    symlink(root.path(), root.path().join("2024/bucle")).expect("el enlace deberia crearse");

    let found = RealFiles.files_under(root.path());

    assert_eq!(found, vec![root.path().join("2024/a.pdf")]);
}
