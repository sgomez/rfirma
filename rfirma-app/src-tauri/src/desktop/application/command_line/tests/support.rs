//! Los ficheros en memoria que leen y escriben las pruebas de la línea de órdenes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::desktop::ports::CommandLineFiles;
use crate::documents::domain::mass_signing::WriteRefusal;

#[derive(Default)]
pub(super) struct FilesInMemory {
    pub(super) files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    pub(super) unwritable: Vec<PathBuf>,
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
}
