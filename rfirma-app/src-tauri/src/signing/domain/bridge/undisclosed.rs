//! El `Debug` de lo que lleva la sesión o los `extraParams`, sin ellos: la sede puede mandar ahí contraseñas (ADR-0030).

use std::fmt;

use super::{PreSignRequest, PreSignature, SealedPreSignature};

impl fmt::Debug for PreSignRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreSignRequest")
            .field("format", &self.format)
            .field("operation", &self.operation)
            .field("algorithm", &self.algorithm)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PreSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreSignature")
            .field("blocks", &self.blocks)
            .field("stamp", &self.stamp)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for SealedPreSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SealedPreSignature")
            .field("signed", &self.signed)
            .field("stamp", &self.stamp)
            .finish_non_exhaustive()
    }
}
