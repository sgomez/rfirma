//! `VersionExtension`: si una versión de un PDF extiende a otra o por qué no; el juicio es del puente.

/// Lo que se sabe de una versión de un PDF comparada con la anterior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionExtension {
    /// Conserva todos los bytes, añade una sola firma, todas son íntegras y no cambia nada más.
    Extends,
    /// Falta o cambia algún byte de la versión anterior.
    PreviousBytesLost,
    /// Añade cero firmas, o más de una.
    NotOneMoreSignature,
    /// Alguna firma no es íntegra.
    BrokenSignature,
    /// La última firma no cubre el documento entero.
    DocumentNotCovered,
    /// Además de firmar, cambia el contenido, una anotación o un campo.
    ContentChanged,
    /// No se puede comparar: ilegible, cifrada o con la tabla de referencias rota.
    NotComparable,
}

impl VersionExtension {
    /// Si la versión cuenta.
    pub fn holds(self) -> bool {
        self == Self::Extends
    }
}

#[cfg(test)]
mod tests;
