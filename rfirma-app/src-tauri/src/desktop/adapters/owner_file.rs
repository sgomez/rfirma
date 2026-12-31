//! `OwnerFile`: un fichero que solo lee su dueño, se sustituye entero o no se toca y se escribe por turnos entre procesos (ADR-0010).

use std::fs;
use std::io::{ErrorKind, Result, Write as _};
use std::path::{Path, PathBuf};

use super::paths::{create_owner_only_file, restrict_to_owner};

/// Un fichero de rFirma en la ruta dada, exista o no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerFile(PathBuf);

impl OwnerFile {
    /// El de esa ruta.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Su ruta.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Lo que contiene; nada, si no existe.
    pub fn read(&self) -> Result<Option<Vec<u8>>> {
        unless_missing(fs::read(&self.0))
    }

    /// Lo borra; no falla si ya no está.
    pub fn erase(&self) -> Result<()> {
        unless_missing(fs::remove_file(&self.0)).map(|_| ())
    }

    /// Lo sustituye por ese contenido: un corte deja el anterior o el nuevo.
    pub fn replace(&self, content: &[u8]) -> Result<()> {
        self.make_its_folder()?;
        let temporary = self.beside(".tmp");
        written_and_synced(&temporary, content)
            .and_then(|()| fs::rename(&temporary, &self.0))
            .inspect_err(|_| {
                let _ = fs::remove_file(&temporary);
            })
    }

    /// El turno para releer y escribir sin pisar a otro proceso; nada, si el sistema de ficheros no tiene cerrojos.
    pub fn turn_to_write(&self) -> Result<Option<fs::File>> {
        self.make_its_folder()?;
        let turn = fs::File::create(self.beside(".lock")).and_then(|file| {
            file.lock()?;
            Ok(file)
        });
        Ok(turn.ok())
    }

    /// La ruta de al lado con ese sufijo.
    pub fn beside(&self, suffix: &str) -> PathBuf {
        let mut name = self.0.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    }

    fn make_its_folder(&self) -> Result<()> {
        let Some(parent) = self.0.parent() else {
            return Ok(());
        };
        fs::create_dir_all(parent)?;
        restrict_to_owner(parent)
    }
}

fn written_and_synced(temporary: &Path, content: &[u8]) -> Result<()> {
    let mut file = create_owner_only_file(temporary)?;
    restrict_to_owner(temporary)?;
    file.write_all(content)?;
    file.sync_all()
}

fn unless_missing<T>(outcome: Result<T>) -> Result<Option<T>> {
    match outcome {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        outcome => outcome.map(Some),
    }
}
