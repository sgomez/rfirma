//! Contexto `rounds` (ADR-0017): la raíz de composición, `RoundsRoot`, con el Drive en el que viven las rondas y quién da acceso a él.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::sync::Arc;

use adapters::drive::{outside_the_runtime, AccountDrive, DriveService, LinkDrive};
pub use application::admission::Ownership;
pub use application::opening::{OpenRound, OpenRounds};
pub use application::participant::{participant_of, Participant};
use application::signing::{Attempt, RoundDesk};
pub use application::signing::{Outcome, Step};
use domain::error::RoundError;
use domain::key::RoundLink;
use domain::round::{CreatedRound, NewRound, Progress};
use ports::{DriveAccess, VersionReader};

use crate::crossing::Failure;
use crate::signing::ports::PreviousSignaturesEngine;

/// La raíz de `rounds`.
pub struct RoundsRoot {
    /// Quién da acceso al Drive de quien organiza.
    pub access: Arc<dyn DriveAccess + Send + Sync>,
    /// El Drive con el que se habla.
    pub drive: DriveService,
    /// Las rondas abiertas en esta sesión.
    pub opened: OpenRounds,
}

impl RoundsRoot {
    /// La de producción, sobre el Drive de Google.
    pub fn on_google() -> Self {
        Self {
            access: Arc::new(adapters::session::NoGoogleSession),
            drive: DriveService::of_google(),
            opened: OpenRounds::default(),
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

    /// Abre la ronda del enlace que haya en el texto y le da un asa, la misma para el mismo enlace; se puede llamar desde tokio.
    pub fn open(
        &self,
        text: &str,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let link = domain::pasted::link_in(text)?;
        outside_the_runtime(|| self.read(&LinkDrive::of(self.drive.clone())?, versions, link))
    }

    fn read(
        &self,
        drive: &LinkDrive,
        versions: &dyn VersionReader,
        link: RoundLink,
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let origin = self.drive.upload_origin();
        let round = application::opening::open(drive, versions, origin, link)?;
        Ok(self.opened.note(round))
    }

    /// Reserva el turno, firma con `sign` la última versión y la publica como quien diga `who`; se puede llamar desde tokio.
    pub fn sign<E: From<RoundError> + Send>(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
        who: &(dyn Fn(&OpenRound) -> Participant + Sync),
        tell: &(dyn Fn(Step) + Sync),
        sign: &(dyn Fn(&[u8]) -> Result<Vec<u8>, E> + Sync),
    ) -> Result<Outcome, E> {
        self.at_the_desk(handle, versions, |desk, attempt| {
            attempt.sign(desk, who, tell, sign)
        })
    }

    /// Deja de esperar el turno de la firma en curso, que lo suelta si ya lo tenía.
    pub fn stop_waiting(&self, handle: &str) -> Result<(), RoundError> {
        self.opened.attempt(handle)?.cancel();
        Ok(())
    }

    /// Dice si cuenta la firma que no se sabía si había llegado; se puede llamar desde tokio.
    pub fn check_the_signature(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<Outcome, RoundError> {
        self.at_the_desk(handle, versions, |desk, attempt| attempt.check(desk))
    }

    fn at_the_desk<T: Send, E: From<RoundError> + Send>(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
        action: impl FnOnce(&RoundDesk<'_>, &Attempt) -> Result<T, E> + Send,
    ) -> Result<T, E> {
        let attempt = self.opened.attempt(handle)?;
        let link = self.opened.get(handle)?.link.clone();
        outside_the_runtime(|| {
            let drive = LinkDrive::of(self.drive.clone())?;
            let read = || Ok(self.read(&drive, versions, link.clone())?.1);
            let desk = RoundDesk {
                writer: &drive,
                read: &read,
                wait: self.drive.wait.as_ref(),
            };
            action(&desk, &attempt)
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
