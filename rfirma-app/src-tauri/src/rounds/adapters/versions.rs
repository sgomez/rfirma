//! Las versiones del documento juzgadas por el puente de `signing`; lo que diga al fallar no se cuenta, porque puede llevar datos del documento.

use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::ports::VersionReader;
use crate::signing::domain::{DocumentSignatures, VersionExtension};
use crate::signing::ports::{PreviousSignaturesEngine, VersionExtensionEngine};

/// El juez de versiones sobre ese motor.
pub struct BridgeVersions<'a, E>(pub &'a E);

impl<E: PreviousSignaturesEngine + VersionExtensionEngine> VersionReader for BridgeVersions<'_, E> {
    fn signatures(&self, version: &[u8]) -> Result<DocumentSignatures, RoundError> {
        crate::signing::read_signatures(version, self.0)
            .map_err(|_| unreadable("no se han podido leer las firmas"))
    }

    fn extends(&self, previous: &[u8], next: &[u8]) -> Result<bool, RoundError> {
        crate::signing::version_extension(previous, next, self.0)
            .map(VersionExtension::holds)
            .map_err(|_| unreadable("no se han podido comparar dos versiones"))
    }
}

fn unreadable(what: &str) -> RoundError {
    RoundError::new(Situation::Unexpected, what)
}
