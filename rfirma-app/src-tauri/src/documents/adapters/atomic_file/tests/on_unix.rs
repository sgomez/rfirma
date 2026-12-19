#![cfg(unix)]

use std::os::unix::fs::{symlink, PermissionsExt};

use super::*;

#[test]
fn replacing_through_a_link_keeps_the_link_and_changes_what_it_points_at() {
    let root = tempfile::tempdir().expect("temporal");
    let real = root.path().join("real.pdf");
    let link = root.path().join("enlace.pdf");
    std::fs::write(&real, b"viejo").expect("deberia escribirse");
    symlink(&real, &link).expect("el enlace deberia crearse");

    replaced(&link, b"nuevo").expect("deberia reemplazarse");

    assert!(link.symlink_metadata().expect("enlace").is_symlink());
    assert_eq!(std::fs::read(&real).expect("deberia estar"), b"nuevo");
    assert!(leftovers_in(root.path()).is_empty());
}

#[test]
fn replacing_keeps_the_mode_of_the_old_file() {
    let root = tempfile::tempdir().expect("temporal");
    let path = root.path().join("x-firmado.pdf");
    std::fs::write(&path, b"viejo").expect("deberia escribirse");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("deberia cambiar el modo");

    replaced(&path, b"nuevo").expect("deberia reemplazarse");

    let mode = std::fs::metadata(&path)
        .expect("metadatos")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_folder_without_write_access_fails_naming_it_and_keeps_the_writable_file() {
    let root = tempfile::tempdir().expect("temporal");
    let folder = root.path().join("sellada");
    std::fs::create_dir(&folder).expect("deberia crearse");
    let path = folder.join("x-firmado.pdf");
    std::fs::write(&path, b"viejo").expect("deberia escribirse");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))
        .expect("deberia cambiar el modo");

    let refused = replaced(&path, b"nuevo");

    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755))
        .expect("deberia restaurarse");
    let reason = refused.expect_err("deberia fallar");
    assert!(reason.contains(&folder.display().to_string()), "{reason}");
    assert_eq!(std::fs::read(&path).expect("deberia seguir"), b"viejo");
    assert!(leftovers_in(&folder).is_empty());
}
