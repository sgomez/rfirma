//! Contexto `rounds` (ADR-0017): la raíz de composición, `RoundsRoot`, con el Drive en el que viven las rondas y quién da acceso a él.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::sync::Arc;

use adapters::drive::{outside_the_runtime, AccountDrive, DriveService, LinkDrive};
pub use application::admission::Ownership;
use domain::error::RoundError;
use domain::round::{CreatedRound, NewRound, Progress};
use ports::DriveAccess;

use crate::crossing::Failure;
use crate::signing::ports::PreviousSignaturesEngine;

/// La raíz de `rounds`.
pub struct RoundsRoot {
    /// Quién da acceso al Drive de quien organiza.
    pub access: Arc<dyn DriveAccess + Send + Sync>,
    /// El Drive con el que se habla.
    pub drive: DriveService,
}

impl RoundsRoot {
    /// La de producción, sobre el Drive de Google.
    pub fn on_google() -> Self {
        Self {
            access: Arc::new(adapters::session::NoGoogleSession),
            drive: DriveService::of_google(),
        }
    }

    /// Crea la ronda con la cuenta de quien organiza; se puede llamar desde tokio.
    pub fn create(
        &self,
        round: &NewRound<'_>,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<CreatedRound, RoundError> {
        outside_the_runtime(|| {
            let token = self.access.access_token()?;
            let drive = AccountDrive::with(self.drive.clone(), token)?;
            let reader = LinkDrive::of(self.drive.clone())?;
            application::creation::create(&drive, &reader, round, progress)
        })
    }
}

/// El nombre con el que la persona organizaría una ronda de este PDF, o nada si no la puede iniciar.
pub fn organizer_of(
    pdf: &[u8],
    engine: &dyn PreviousSignaturesEngine,
    ownership: Ownership<'_>,
) -> Result<Option<String>, Failure> {
    if !application::admission::admits_another_signature(pdf) {
        return Ok(None);
    }
    let signatures = crate::signing::read_signatures(pdf, engine)?;
    Ok(application::admission::organizer_of(&signatures, ownership))
}
