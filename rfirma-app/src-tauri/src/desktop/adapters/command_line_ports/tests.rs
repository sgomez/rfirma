#![cfg(unix)]

use std::os::unix::fs::{symlink, PermissionsExt};

use super::*;

#[test]
fn an_unreadable_subfolder_is_named_and_the_rest_of_the_folder_still_comes_out() {
    let root = tempfile::tempdir().expect("temporal");
    let closed = root.path().join("cerrada");
    std::fs::create_dir(&closed).expect("la subcarpeta deberia crearse");
    std::fs::write(closed.join("b.pdf"), b"%PDF").expect("deberia escribirse");
    std::fs::write(root.path().join("a.pdf"), b"%PDF").expect("deberia escribirse");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000))
        .expect("los permisos deberian cambiar");

    let walk = DiskFiles.files_under(root.path());

    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755))
        .expect("los permisos deberian volver");
    assert_eq!(walk.files, vec![root.path().join("a.pdf")]);
    assert_eq!(
        walk.unreadable
            .iter()
            .map(|(folder, _)| folder)
            .collect::<Vec<_>>(),
        vec![&closed]
    );
}

#[test]
fn a_link_to_a_folder_is_not_walked_into_and_a_loop_ends() {
    let root = tempfile::tempdir().expect("temporal");
    std::fs::write(root.path().join("a.pdf"), b"%PDF").expect("deberia escribirse");
    symlink(root.path(), root.path().join("bucle")).expect("el enlace deberia crearse");

    let walk = DiskFiles.files_under(root.path());

    assert_eq!(walk.files, vec![root.path().join("a.pdf")]);
    assert!(walk.unreadable.is_empty(), "{:?}", walk.unreadable);
}
