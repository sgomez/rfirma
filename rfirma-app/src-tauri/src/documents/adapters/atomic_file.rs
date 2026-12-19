//! Escribir un fichero sin que nadie lo vea a medio escribir: un temporal en su carpeta, `fsync` y un enlace que no pisa nada o un `rename` que reemplaza.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::documents::domain::mass_signing::WriteRefusal;

/// Deja los bytes en la ruta si no hay nada en ella; el temporal no se queda nunca.
pub fn written(path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
    if path.symlink_metadata().is_ok() {
        return Err(WriteRefusal::Taken);
    }
    std::fs::create_dir_all(folder_of(path)).map_err(failed)?;
    let temporary = temporary_beside(path);
    let result = filled(&temporary, bytes)
        .map_err(failed)
        .and_then(|()| linked(&temporary, path));
    let _ = std::fs::remove_file(&temporary);
    result
}

/// Deja los bytes en la ruta, reemplazando lo que hubiera sin perder nunca el fichero viejo a medias (ADR-0011).
pub fn replaced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let target = followed(path);
    let temporary = temporary_beside(&target);
    let result = filled(&temporary, bytes)
        .map_err(|error| in_folder_of(&target, &error))
        .and_then(|()| renamed_over(&temporary, &target));
    let _ = std::fs::remove_file(&temporary);
    result
}

fn followed(path: &Path) -> PathBuf {
    if !path.symlink_metadata().is_ok_and(|kind| kind.is_symlink()) {
        return path.to_path_buf();
    }
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        let pointed_at = std::fs::read_link(path).unwrap_or_default();
        path.parent().unwrap_or(Path::new("")).join(pointed_at)
    })
}

fn in_folder_of(target: &Path, error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => format!(
            "no se puede escribir en la carpeta «{}» ({error})",
            folder_of(target).display()
        ),
        _ => error.to_string(),
    }
}

fn renamed_over(temporary: &Path, target: &Path) -> Result<(), String> {
    if let Ok(old) = std::fs::metadata(target) {
        std::fs::set_permissions(temporary, old.permissions())
            .map_err(|error| error.to_string())?;
    }
    std::fs::rename(temporary, target).map_err(|error| error.to_string())?;
    synced_folder_of(target);
    Ok(())
}

fn temporary_beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(
        ".{name}.{}-{}.rfirma-tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn filled(temporary: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)?;
    file.write_all(bytes).and_then(|()| file.sync_all())
}

fn linked(temporary: &Path, path: &Path) -> Result<(), WriteRefusal> {
    match std::fs::hard_link(temporary, path) {
        Ok(()) => {
            synced_folder_of(path);
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(WriteRefusal::Taken),
        // Sin enlaces duros (FAT, algunos FUSE) queda renombrar, con el hueco entre mirar y renombrar.
        Err(_) if path.symlink_metadata().is_err() => {
            std::fs::rename(temporary, path).map_err(failed)?;
            synced_folder_of(path);
            Ok(())
        }
        Err(_) => Err(WriteRefusal::Taken),
    }
}

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

fn synced_folder_of(path: &Path) {
    let _ = File::open(folder_of(path)).and_then(|folder| folder.sync_all());
}

fn failed(error: std::io::Error) -> WriteRefusal {
    WriteRefusal::Failed(error.to_string())
}

#[cfg(test)]
mod tests;
