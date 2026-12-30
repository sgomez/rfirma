//! El PDF que se va a firmar, tras el puerto `DocumentBytes`: el disco, `RealDocumentBytes`, o unos bytes que no pasan por él, `DocumentInMemory`.

use std::path::Path;

use crate::signing::ports::DocumentBytes;

/// Los documentos leídos del sistema de ficheros de esta máquina.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealDocumentBytes;

impl DocumentBytes for RealDocumentBytes {
    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|error| error.to_string())
    }
}

/// Un documento que ya está en memoria, sea cual sea la ruta que se pida.
#[derive(Clone, Copy)]
pub struct DocumentInMemory<'a>(pub &'a [u8]);

impl DocumentBytes for DocumentInMemory<'_> {
    fn read(&self, _path: &Path) -> Result<Vec<u8>, String> {
        Ok(self.0.to_vec())
    }
}
