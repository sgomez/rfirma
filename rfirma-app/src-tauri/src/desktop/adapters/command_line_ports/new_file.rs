//! Un fichero nuevo que nadie ve a medio escribir: un temporal en su carpeta, `fsync` y un enlace que no pisa nada.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::documents::domain::mass_signing::WriteRefusal;

/// Deja los bytes en la ruta si no hay nada en ella; el temporal no se queda nunca.
pub(super) fn written(path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
    if path.symlink_metadata().is_ok() {
        return Err(WriteRefusal::Taken);
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let temporary = temporary_beside(path);
    let result = filled(&temporary, bytes).and_then(|()| linked(&temporary, path));
    let _ = std::fs::remove_file(&temporary);
    result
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

fn filled(temporary: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)
        .map_err(failed)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(failed)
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

fn synced_folder_of(path: &Path) {
    if let Some(folder) = path.parent() {
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
    }
}

fn failed(error: std::io::Error) -> WriteRefusal {
    WriteRefusal::Failed(error.to_string())
}

#[cfg(test)]
mod tests;
