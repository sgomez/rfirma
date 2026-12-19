//! Los ficheros en memoria que leen y escriben las pruebas de la línea de órdenes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::desktop::ports::{CommandLineFiles, FolderWalk};
use crate::documents::domain::mass_signing::WriteRefusal;

#[derive(Default)]
pub(super) struct FilesInMemory {
    pub(super) files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    pub(super) unwritable: Vec<PathBuf>,
    pub(super) folders: Vec<PathBuf>,
    pub(super) unreadable: Vec<PathBuf>,
}

impl FilesInMemory {
    pub(super) fn with(path: &str, bytes: &[u8]) -> Self {
        let files = Self::default();
        files
            .files
            .borrow_mut()
            .insert(PathBuf::from(path), bytes.to_vec());
        files
    }

    pub(super) fn at(&self, path: &str) -> Option<Vec<u8>> {
        self.files.borrow().get(Path::new(path)).cloned()
    }
}

impl CommandLineFiles for FilesInMemory {
    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        self.files
            .borrow()
            .get(path)
            .cloned()
            .ok_or_else(|| "no existe".to_owned())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
        if self.unwritable.iter().any(|unwritable| unwritable == path) {
            return Err(WriteRefusal::Failed("disco lleno".to_owned()));
        }
        let mut files = self.files.borrow_mut();
        if files.contains_key(path) {
            return Err(WriteRefusal::Taken);
        }
        files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.folders.iter().any(|folder| folder == path)
            || self
                .files
                .borrow()
                .keys()
                .any(|file| file.starts_with(path) && file != path)
    }

    fn files_under(&self, folder: &Path) -> FolderWalk {
        let hidden = |file: &Path| {
            self.unreadable
                .iter()
                .any(|closed| file.starts_with(closed))
        };
        FolderWalk {
            files: self
                .files
                .borrow()
                .keys()
                .filter(|file| file.starts_with(folder) && !hidden(file))
                .cloned()
                .collect(),
            unreadable: self
                .unreadable
                .iter()
                .filter(|closed| closed.starts_with(folder))
                .map(|closed| (closed.clone(), "permiso denegado".to_owned()))
                .collect(),
        }
    }

    fn canonical(&self, path: &Path) -> PathBuf {
        path.to_path_buf()
    }
}
