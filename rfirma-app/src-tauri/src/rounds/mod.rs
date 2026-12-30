//! Contexto `rounds` (ADR-0017): la raíz de composición, `RoundsRoot`, con el Drive en el que viven las rondas y quién da acceso a él, y las rondas que recuerda este equipo.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::sync::Arc;

use adapters::drive::{outside_the_runtime, AccountDrive, DriveService, LinkDrive};
pub use application::admission::Ownership;
pub use application::following::keep_checking;
use application::following::{Reading, RoundNews};
pub use application::opening::{OpenRound, OpenRounds};
pub use application::participant::{participant_of, Participant};
pub use application::remembering::Remembered;
use domain::error::{RoundError, Situation};
use domain::key::RoundLink;
use domain::round::{CreatedRound, NewRound, Progress};
use ports::{DriveAccess, VersionReader};

use crate::crossing::Failure;
use crate::identity::domain::certificate::TokenCertificate;
use crate::signing::ports::PreviousSignaturesEngine;

/// La raíz de `rounds`.
pub struct RoundsRoot {
    /// Quién da acceso al Drive de quien organiza.
    pub access: Arc<dyn DriveAccess + Send + Sync>,
    /// El Drive con el que se habla.
    pub drive: DriveService,
    /// Las rondas abiertas en esta sesión.
    pub opened: OpenRounds,
    /// Las que recuerda este equipo.
    pub remembered: Remembered,
}

impl RoundsRoot {
    /// La de producción, sobre el Drive de Google, con las rondas de este equipo.
    pub fn on_google(remembered: Remembered) -> Self {
        Self {
            access: Arc::new(adapters::session::NoGoogleSession),
            drive: DriveService::of_google(),
            opened: OpenRounds::default(),
            remembered,
        }
    }

    /// Crea la ronda con la cuenta de quien organiza y la recuerda; se puede llamar desde tokio.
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
        .inspect(|created| self.remembered.created(round, created))
    }

    /// Abre la ronda del enlace que haya en el texto, la recuerda y da su asa, la misma para el mismo enlace; se puede llamar desde tokio.
    pub fn open(
        &self,
        text: &str,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        self.open_link(domain::pasted::link_in(text)?, versions)
    }

    /// Vuelve a abrir una ronda recordada, sin su mensaje; se puede llamar desde tokio.
    pub fn open_again(
        &self,
        id: &str,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        self.open_link(self.remembered.link_of(id)?, versions)
    }

    fn open_link(
        &self,
        link: RoundLink,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let id = link.fingerprint();
        let round = outside_the_runtime(|| {
            let reader = LinkDrive::of(self.drive.clone())?;
            application::opening::open(&reader, versions, self.drive.upload_origin(), link)
        })
        .inspect_err(|error| {
            if error.situation() == Situation::LinkGone {
                self.remembered.is_gone(&id);
            }
        })?;
        self.remembered.opened(&round);
        Ok(self.opened.note(round))
    }

    /// Consulta las rondas recordadas y cuenta lo que ha cambiado, si ha cambiado algo.
    pub fn check(&self, versions: &(dyn VersionReader + Sync)) -> Option<RoundNews> {
        outside_the_runtime(|| {
            let reader = LinkDrive::of(self.drive.clone()).ok()?;
            self.remembered.check(&Reading {
                reader: &reader,
                versions,
                upload_origin: self.drive.upload_origin(),
            })
        })
    }

    /// Quién es la persona en una ronda abierta con ese certificado, o quién dijo ser la última vez; se recuerda.
    pub fn participant(
        &self,
        id: &str,
        certificate: &TokenCertificate,
        chosen: Option<usize>,
    ) -> Result<Participant, RoundError> {
        let round = self.opened.get(id)?;
        let mut participant = participant_of(&round, certificate, chosen);
        if participant == Participant::Unknown && chosen.is_none() {
            participant = participant_of(&round, certificate, self.remembered.person_in(id));
        }
        if let Participant::AlreadySigned(person) | Participant::ToSign(person) = participant {
            self.remembered.note_the_person(id, person);
        }
        Ok(participant)
    }

    /// Quita de la lista una ronda que organiza otra persona, con su enlace.
    pub fn forget(&self, id: &str) -> Result<(), RoundError> {
        self.remembered.forget(id)?;
        self.opened.close(id);
        Ok(())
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

#[cfg(test)]
mod tests;
