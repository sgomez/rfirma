//! Contexto `rounds` (ADR-0017): la raíz de composición, `RoundsRoot`, con el Drive en el que viven las rondas, y `GoogleSession`, la sesión que da acceso a él.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod ports;

use std::sync::Arc;

use adapters::drive::{outside_the_runtime, AccountDrive, DriveService, LinkDrive};
use adapters::google::{client_of_this_build, GoogleService};
use adapters::kept_secret::SecretInKeyring;
use adapters::way_back::Loopback;
pub use application::admission::Ownership;
use application::client::Clients;
pub use application::opening::{OpenRound, OpenRounds};
pub use application::participant::{participant_of, Participant};
use application::session::Session;
use application::signing::{Attempt, RoundDesk, SignedVersion};
pub use application::signing::{Outcome, Step};
use domain::access::AccessToken;
use domain::error::{RoundError, Situation};
use domain::google::{GoogleClient, SessionState};
use domain::key::RoundLink;
use domain::round::{CreatedRound, NewRound, Progress};
use ports::{DriveAccess, OwnClientMemory, VersionReader};

use crate::crossing::Failure;
use crate::identity::ports::NamedSecretsFactory;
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
    /// La de producción, sobre el Drive de Google y con esa sesión.
    pub fn on_google(session: Arc<GoogleSession>) -> Self {
        Self {
            access: session,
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
        self.with_the_account(|drive| {
            let reader = LinkDrive::of(self.drive.clone())?;
            application::creation::create(drive, &reader, round, progress)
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
        save: &dyn Fn(&str, &[u8]) -> Result<T, E>,
    ) -> Result<T, E> {
        let link = self.opened.get(handle)?.link.clone();
        let (_, round) =
            outside_the_runtime(|| self.read(&LinkDrive::of(self.drive.clone())?, versions, link))?;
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
            let read = || Ok(self.read(&drive, versions, link.clone())?.1);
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
