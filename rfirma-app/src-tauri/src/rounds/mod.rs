//! Contexto `rounds` (ADR-0017): la raíz de composición, `RoundsRoot`, con el Drive en el que viven las rondas, las que recuerda este equipo y `GoogleSession`, la sesión que da acceso a él.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::sync::Arc;

use adapters::drive::{outside_the_runtime, AccountDrive, DriveService, LinkDrive};
use adapters::google::{client_of_this_build, GoogleService};
use adapters::kept_secret::SecretInKeyring;
use adapters::way_back::Loopback;
pub use application::admission::{organizer_as_asked, Organizer, Ownership, Sharing};
use application::client::Clients;
use application::deniable::KeyringRefusal;
pub use application::following::keep_checking;
use application::following::{CheckMoment, Reading, RoundsCheck};
use application::opening::open_from;
pub use application::opening::{OpenRound, OpenRounds};
pub use application::participant::{participant_of, Participant};
pub use application::remembering::Remembered;
use application::session::Session;
use application::signing::{Attempt, RoundDesk, SignedVersion};
pub use application::signing::{Outcome, Step};
use domain::access::AccessToken;
use domain::error::{RoundError, Situation};
use domain::google::{GoogleClient, SessionState};
use domain::key::RoundLink;
use domain::round::{CreatedRound, NewRound, Progress};
use ports::{DriveAccess, OrganizerDrive as _, OwnClientMemory, RoundsMemory, VersionReader};

use crate::crossing::Failure;
use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::ports::NamedSecretsFactory;
use crate::signing::domain::VersionExtension;
use crate::signing::ports::{PreviousSignaturesEngine, VersionExtensionEngine};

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
    /// La de producción, sobre el Drive de Google, con esa sesión y las rondas de este equipo.
    pub fn on_google(session: Arc<GoogleSession>, remembered: Remembered) -> Self {
        Self {
            access: session,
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
        self.with_the_account(|drive| {
            let reader = LinkDrive::of(self.drive.clone())?;
            application::creation::create(drive, &reader, round, progress)
        })
        .inspect(|created| self.remembered.created(round, created))
    }

    /// La dirección de la cuenta con la que se ha iniciado la sesión; se puede llamar desde tokio.
    pub fn account_email(&self) -> Result<String, RoundError> {
        self.with_the_account(|drive| drive.account_email())
    }

    /// Abre la ronda del enlace que haya en el texto, la recuerda y le da un asa, la misma para el mismo enlace; se puede llamar desde tokio.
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

    /// Vuelve a leer una ronda abierta, también sin llavero; se puede llamar desde tokio.
    pub fn look_again(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let link = self.opened.get(handle)?.link.clone();
        outside_the_runtime(|| self.read(None, &LinkDrive::of(self.drive.clone())?, versions, link))
    }

    fn open_link(
        &self,
        link: RoundLink,
        versions: &(dyn VersionReader + Sync),
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let (id, round) = outside_the_runtime(|| {
            self.read(None, &LinkDrive::of(self.drive.clone())?, versions, link)
        })?;
        self.remembered.opened(&round);
        Ok((id, round))
    }

    /// Consulta las rondas recordadas y lo cuenta con `tell`, o se une a la consulta que ya esté en marcha; se puede llamar desde tokio.
    pub fn check(
        &self,
        versions: &(dyn VersionReader + Sync),
        tell: &dyn Fn(CheckMoment<'_>),
    ) -> Arc<RoundsCheck> {
        self.remembered.checking.join(|| {
            tell(CheckMoment::Started);
            let check = outside_the_runtime(|| match LinkDrive::of(self.drive.clone()) {
                Ok(reader) => self.remembered.check(&Reading {
                    reader: &reader,
                    versions,
                    upload_origin: self.drive.upload_origin(),
                }),
                Err(error) => self.remembered.unchecked(&error),
            });
            tell(CheckMoment::Finished(&check));
            check
        })
    }

    /// Quién es la persona en esa ronda; recuerda lo que ha dicho y con qué ha firmado.
    pub fn participant(
        &self,
        round: &OpenRound,
        certificate: Option<&TokenCertificate>,
        chosen: Option<usize>,
    ) -> Participant {
        let id = round.link.fingerprint();
        if round.invitation.organizer.is_none() && self.remembered.was_created_here(&id) {
            return Participant::NotASigner;
        }
        let remembered = self.remembered.person_in(&id);
        let participant = participant_of(round, certificate, chosen, remembered);
        match participant {
            Participant::AlreadySigned(person) => self.remembered.note_the_person(&id, person),
            Participant::ToSign(person) if chosen == Some(person) => {
                self.remembered.note_the_person(&id, person)
            }
            _ => {}
        }
        participant
    }

    /// Lo que lleva el mensaje: de una abierta, que ya tiene el enlace, o de una recordada que organiza la persona.
    pub fn share_again(&self, id: &str) -> Result<CreatedRound, RoundError> {
        match self.opened.get(id) {
            Ok(round) => Ok(CreatedRound {
                link: round.link.clone(),
                expires_at: round.invitation.expires_at(),
            }),
            Err(_) => self.remembered.to_share_again(id),
        }
    }

    /// Deja de compartir la ronda: borra su carpeta con la cuenta de quien organiza y la olvida; se puede llamar desde tokio.
    pub fn stop_sharing(&self, id: &str) -> Result<(), RoundError> {
        let link = match self.opened.get(id) {
            Ok(round) => round.link.clone(),
            Err(_) => self.remembered.link_of(id)?,
        };
        self.with_the_account(|drive| {
            let reader = LinkDrive::of(self.drive.clone())?;
            application::cancelling::cancel(drive, &reader, &link)
        })?;
        self.remembered.stopped_sharing(id)?;
        self.opened.close(id);
        Ok(())
    }

    /// Quita de la lista una ronda, con su enlace.
    pub fn forget(&self, id: &str) -> Result<(), RoundError> {
        self.remembered.forget(id)?;
        self.opened.close(id);
        Ok(())
    }

    fn read(
        &self,
        known: Option<&OpenRound>,
        drive: &LinkDrive,
        versions: &dyn VersionReader,
        link: RoundLink,
    ) -> Result<(String, Arc<OpenRound>), RoundError> {
        let origin = self.drive.upload_origin();
        let id = link.fingerprint();
        let invitation = link.invitation.clone();
        let round = open_from(known, drive, versions, origin, link).inspect_err(|error| {
            if error.situation() == Situation::LinkGone {
                self.remembered.is_gone(&id, drive, &invitation);
            }
        })?;
        self.remembered.is_as_read(&round);
        Ok(self.opened.note(round))
    }

    /// Reserva el turno, firma con `sign` la última versión y la publica como quien diga `who`; se puede llamar desde tokio.
    pub fn sign<E: From<RoundError> + Send>(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
        who: &(dyn Fn(&OpenRound) -> Participant + Sync),
        tell: &(dyn Fn(Step) + Sync),
        sign: &(dyn Fn(&[u8]) -> SignedVersion<E> + Sync),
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

    /// Vuelve a leer la ronda y, si han firmado todos, entrega a `save` el nombre del documento y el PDF; se puede llamar desde tokio.
    pub fn save_signed_by_all<T, E: From<RoundError>>(
        &self,
        handle: &str,
        versions: &(dyn VersionReader + Sync),
        save: impl FnOnce(&str, &[u8]) -> Result<T, E>,
    ) -> Result<T, E> {
        let (_, round) = self.look_again(handle, versions)?;
        if !round.pending().is_empty() {
            let missing = RoundError::new(Situation::NotSignedByAll, "falta alguien por firmar");
            return Err(missing.into());
        }
        save(&round.invitation.document_name, &round.standing.latest)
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
            let read = || {
                let known = self.opened.get(handle).ok();
                let (_, round) = self.read(known.as_deref(), &drive, versions, link.clone())?;
                Ok(round)
            };
            let desk = RoundDesk {
                writer: &drive,
                read: &read,
                wait: self.drive.wait.as_ref(),
            };
            action(&desk, &attempt)
        })
    }

    /// Hace algo en el Drive de quien organiza; si rechaza el acceso, lo repite una vez con otro nuevo.
    fn with_the_account<T: Send>(
        &self,
        action: impl Fn(&AccountDrive) -> Result<T, RoundError> + Sync,
    ) -> Result<T, RoundError> {
        let account = || AccountDrive::with(self.drive.clone(), self.access.access_token()?);
        outside_the_runtime(|| match action(&account()?) {
            Err(error) if error.situation() == Situation::SessionNeeded => {
                self.access.token_was_rejected();
                action(&account()?)
            }
            done => done,
        })
    }
}

/// Donde se recuerda el cliente propio.
pub type OwnClientSettings = Arc<dyn OwnClientMemory + Send + Sync>;

/// La sesión de Google de quien organiza, con el navegador, el llavero y el servidor de Google.
pub struct GoogleSession(Session);

impl GoogleSession {
    /// La de producción, con el cliente que lleva esta compilación.
    pub fn of_this_build(secrets: NamedSecretsFactory, own: OwnClientSettings) -> Self {
        let google = GoogleService::of_google();
        Self::with(client_of_this_build(), google, secrets, own)
    }

    /// La de ese cliente, contra ese servidor y sobre ese llavero.
    pub fn with(
        client: Option<GoogleClient>,
        google: GoogleService,
        secrets: NamedSecretsFactory,
        own: OwnClientSettings,
    ) -> Self {
        let secret = SecretInKeyring::of_the_own_client(secrets.clone());
        let clients = Clients::with(client, own, Box::new(secret));
        let keyring = SecretInKeyring::of_the_session(secrets);
        Self(Session::with(clients, Box::new(google), Box::new(keyring)))
    }

    fn refusal(&self) -> KeyringRefusal {
        self.0.refusal()
    }

    /// Cómo está la sesión, sin preguntar a Google.
    pub fn state(&self) -> SessionState {
        self.0.state()
    }

    /// Abre la página de Google con `open`, espera a que la persona acepte y dice cómo queda la sesión; `goodbye` es lo que se lee al acabar.
    pub fn sign_in(
        &self,
        goodbye: &str,
        open: &dyn Fn(&str) -> Result<(), RoundError>,
    ) -> Result<SessionState, RoundError> {
        self.0
            .sign_in(&|| Ok(Arc::new(Loopback::listening(goodbye)?)), open)
    }

    /// El identificador del cliente propio, si hay uno puesto.
    pub fn own_client_id(&self) -> Option<String> {
        self.0.own_client_id()
    }

    /// Pone el cliente del fichero que descarga la consola de Google en lugar del que hubiera, y cierra la sesión.
    pub fn use_own_client(&self, file: &[u8]) -> Result<SessionState, RoundError> {
        self.0
            .use_own_client(GoogleClient::in_downloaded_file(file)?)
    }

    /// Quita el cliente propio y cierra la sesión.
    pub fn forget_own_client(&self) -> Result<SessionState, RoundError> {
        self.0.forget_own_client()
    }

    /// Deja de esperar al navegador.
    pub fn cancel_sign_in(&self) {
        self.0.cancel_sign_in();
    }

    /// Borra la sesión y la revoca en Google.
    pub fn sign_out(&self) -> Result<SessionState, RoundError> {
        self.0.sign_out()
    }
}

impl DriveAccess for GoogleSession {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        self.0.access_token()
    }

    fn token_was_rejected(&self) {
        self.0.token_was_rejected();
    }
}

/// La sesión de Google y las rondas de este escritorio, sobre esa memoria y ese llavero.
pub fn of_this_desktop<M>(
    memory: Arc<M>,
    secrets: NamedSecretsFactory,
) -> (Arc<GoogleSession>, RoundsRoot)
where
    M: OwnClientMemory + RoundsMemory + Send + Sync + 'static,
{
    let google = GoogleSession::of_this_build(secrets.clone(), memory.clone());
    let google = Arc::new(google);
    let remembered = remembered_in(memory, secrets).heeding(google.refusal());
    let rounds = RoundsRoot::on_google(google.clone(), remembered);
    (google, rounds)
}

/// Las rondas que recuerda este equipo: los enlaces, en ese llavero, y lo demás, en esa memoria.
pub fn remembered_in(
    memory: Arc<dyn RoundsMemory + Send + Sync>,
    secrets: NamedSecretsFactory,
) -> Remembered {
    Remembered::of(memory, Arc::new(adapters::links::KeyringLinks(secrets)))
}

/// Cómo organizaría la persona una ronda de este PDF, o nada si no se puede compartir.
pub fn organizer_of<E: PreviousSignaturesEngine + VersionExtensionEngine>(
    pdf: &[u8],
    engine: &E,
    ownership: Ownership<'_>,
) -> Result<Option<Organizer>, Failure> {
    if !application::admission::admits_another_signature(pdf) {
        return Ok(None);
    }
    if crate::signing::version_extension(pdf, pdf, engine)? == VersionExtension::NotComparable {
        return Ok(None);
    }
    let signatures = crate::signing::read_signatures(pdf, engine)?;
    Ok(application::admission::organizer_of(&signatures, ownership))
}

/// Lo que se compartiría de este PDF, o nada si no admite una ronda.
pub fn sharing_of<E: PreviousSignaturesEngine + VersionExtensionEngine>(
    pdf: &[u8],
    engine: &E,
    ownership: Ownership<'_>,
) -> Result<Option<Sharing>, Failure> {
    let organizer = organizer_of(pdf, engine, ownership)?;
    Ok(organizer.map(|organizer| Sharing::of(pdf, organizer)))
}

#[cfg(test)]
mod tests;
