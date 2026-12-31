//! La sesión de Google de quien organiza: iniciarla en el navegador, dar acceso a Drive mientras valga, olvidarla cuando deje de valer y cerrarla.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::identity::domain::keyring::KeyringError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::lock;
use crate::rounds::application::client::Clients;
use crate::rounds::application::deniable::{DeniableSecret, KeyringRefusal};
use crate::rounds::application::remembering::closed;
use crate::rounds::domain::access::AccessToken;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::{
    reaches_drive, Authorization, GoogleClient, Reply, SessionState,
};
use crate::rounds::ports::{GoogleAuthorization, Grant, KeptSecret, WayBack};

/// Un *token* de acceso se renueva este rato antes de caducar.
const MARGIN: Duration = Duration::from_secs(60);

/// La sesión, viva mientras lo esté rFirma.
pub struct Session {
    clients: Clients,
    google: Box<dyn GoogleAuthorization + Send + Sync>,
    keyring: DeniableSecret,
    live: Mutex<Live>,
    waiting: Mutex<Option<Arc<dyn WayBack>>>,
}

#[derive(Default)]
struct Live {
    refresh: Option<ProtectedSecret>,
    access: Option<(AccessToken, SystemTime)>,
    kept: bool,
}

/// Una sesión que no se ha podido borrar del llavero ni consta que se haya revocado.
struct NotErased {
    why: KeyringError,
    was_kept: bool,
}

impl Live {
    fn recalled(&mut self, refresh: Option<ProtectedSecret>) {
        self.kept = refresh.is_some();
        self.refresh = refresh;
    }
}

impl Session {
    /// Una sobre esos clientes, ese servidor y ese llavero; sin cliente, no se puede iniciar.
    pub fn with(
        clients: Clients,
        google: Box<dyn GoogleAuthorization + Send + Sync>,
        keyring: Box<dyn KeptSecret + Send + Sync>,
    ) -> Self {
        let keyring = DeniableSecret::of(keyring, clients.refusal());
        Self {
            clients,
            google,
            keyring,
            live: Mutex::default(),
            waiting: Mutex::default(),
        }
    }

    /// La negativa al llavero que oye esta sesión.
    pub fn refusal(&self) -> KeyringRefusal {
        self.clients.refusal()
    }

    /// Cómo está, sin preguntar a Google.
    pub fn state(&self) -> SessionState {
        if self.clients.in_use_without_insisting().is_none() {
            return SessionState::NoClient;
        }
        let mut live = lock(&self.live);
        if live.refresh.is_none() {
            live.recalled(self.keyring.read_without_insisting());
        }
        match (&live.refresh, live.kept) {
            (None, _) => SessionState::SignedOut,
            (Some(_), true) => SessionState::SignedIn,
            (Some(_), false) => SessionState::SignedInUntilExit,
        }
    }

    /// Abre la página de Google, espera a que el navegador vuelva y dice cómo queda la sesión; que la persona cancele no es un fallo.
    pub fn sign_in(
        &self,
        listen: &dyn Fn() -> Result<Arc<dyn WayBack>, RoundError>,
        open: &dyn Fn(&str) -> Result<(), RoundError>,
    ) -> Result<SessionState, RoundError> {
        let client = self.client()?;
        let authorization = Authorization::generated()?;
        let back = listen()?;
        self.wait_only_for(Some(back.clone()));
        let granted = open(&authorization.url(self.google.page(), &client, back.address())?)
            .and_then(|()| self.granted(&client, &authorization, back.as_ref()));

        let mut live = lock(&self.live);
        let still_wanted = self.no_longer_waits_for(&back);
        if let Some((grant, refresh)) = granted?.filter(|_| still_wanted) {
            self.keep(&mut live, refresh);
            live.access = Some(until_it_expires(&grant));
        }
        drop(live);
        Ok(self.state())
    }

    /// Lo que Google concede tras volver del navegador, o nada si la persona no quiere.
    fn granted(
        &self,
        client: &GoogleClient,
        authorization: &Authorization,
        back: &dyn WayBack,
    ) -> Result<Option<(Grant, ProtectedSecret)>, RoundError> {
        let refused = |why: &str| RoundError::new(Situation::Refused, why);
        let code = match back.wait(&|target| authorization.reply_in(target)) {
            None | Some(Reply::Declined) => return Ok(None),
            Some(Reply::Refused) => return Err(refused("Google no ha dado permiso")),
            Some(Reply::Granted(code)) => code,
        };
        let mut grant =
            self.google
                .redeem(client, &code, authorization.verifier(), back.address())?;
        if !reaches_drive(&grant.scope) {
            return Ok(None);
        }
        let refresh = grant
            .refresh
            .take()
            .ok_or_else(|| refused("Google no ha dado una sesion que guardar"))?;
        Ok(Some((grant, refresh)))
    }

    /// Deja de esperar al navegador.
    pub fn cancel_sign_in(&self) {
        self.wait_only_for(None);
    }

    /// La borra de este equipo y la revoca; sin conexión, solo la borra.
    pub fn sign_out(&self) -> Result<SessionState, RoundError> {
        match self.erase() {
            Ok(()) => Ok(self.state()),
            Err(left) => Err(still_kept(left.why)),
        }
    }

    fn erase(&self) -> Result<(), NotErased> {
        self.cancel_sign_in();
        let mut live = lock(&self.live);
        // Con el llavero negado tampoco se puede borrar: pedirlo solo repetiría la pregunta.
        let erased = match self.recall(&mut live) {
            Err(_) => Err(KeyringError::AccessDenied),
            Ok(()) => self.keyring.forget(),
        };
        let Live {
            refresh,
            kept: was_kept,
            ..
        } = std::mem::take(&mut *live);
        drop(live);
        let revoked = refresh.is_some_and(|refresh| self.google.revoke(&refresh).is_ok());
        match erased {
            Ok(()) | Err(KeyringError::NoKeyring) => Ok(()),
            // Revocar una que no se guardó no dice nada de la que siga en el llavero.
            Err(_) if revoked && was_kept => Ok(()),
            Err(why) => Err(NotErased { why, was_kept }),
        }
    }

    /// Un *token* que valga ahora; `SessionNeeded`, si hay que volver a iniciar la sesión.
    pub fn access_token(&self) -> Result<AccessToken, RoundError> {
        let client = self.client()?;
        let mut live = lock(&self.live);
        if let Some((access, until)) = &live.access {
            if SystemTime::now() < *until {
                return Ok(access.clone());
            }
        }
        self.recall(&mut live)?;
        let Some(refresh) = &live.refresh else {
            return Err(RoundError::new(
                Situation::SessionNeeded,
                "no hay sesion de Google",
            ));
        };
        let mut grant = self.google.renew(&client, refresh).inspect_err(|error| {
            if error.situation() == Situation::SessionNeeded {
                *live = Live::default();
                let _ = self.keyring.forget();
            }
        })?;
        if let Some(refresh) = grant.refresh.take() {
            self.keep(&mut live, refresh);
        }
        live.access = Some(until_it_expires(&grant));
        Ok(grant.access)
    }

    /// El *token* que se dio ya no vale, aunque no haya caducado.
    pub fn token_was_rejected(&self) {
        lock(&self.live).access = None;
    }

    /// El identificador del cliente propio, si hay uno puesto.
    pub fn own_client_id(&self) -> Option<String> {
        self.clients.own_id()
    }

    /// Cierra la sesión y pone ese cliente propio.
    pub fn use_own_client(&self, own: GoogleClient) -> Result<SessionState, RoundError> {
        self.close_for_another_client()?;
        self.clients.put(own)?;
        Ok(self.state())
    }

    /// Cierra la sesión y quita el cliente propio; si no hay ninguno, no toca nada.
    pub fn forget_own_client(&self) -> Result<SessionState, RoundError> {
        if self.clients.own_id().is_some() {
            self.close_for_another_client()?;
            self.clients.remove()?;
        }
        Ok(self.state())
    }

    /// Un llavero que no contesta no impide cambiar de cliente; uno negado o una sesión que sigue en él, sí.
    fn close_for_another_client(&self) -> Result<(), RoundError> {
        match self.erase() {
            Err(left) if left.was_kept => Err(still_kept(left.why)),
            Err(left) if left.why == KeyringError::AccessDenied => Err(closed(left.why)),
            _ => Ok(()),
        }
    }

    fn client(&self) -> Result<GoogleClient, RoundError> {
        self.clients.in_use()?.ok_or_else(|| {
            RoundError::new(
                Situation::NoGoogleClient,
                "no hay cliente de Google que usar",
            )
        })
    }

    fn recall(&self, live: &mut Live) -> Result<(), RoundError> {
        if live.refresh.is_none() {
            live.recalled(self.keyring.read()?);
        }
        Ok(())
    }

    fn keep(&self, live: &mut Live, refresh: ProtectedSecret) {
        live.kept = self.keyring.save(&refresh).is_ok();
        live.refresh = Some(refresh);
    }

    /// Un solo inicio a la vez: el que esperaba se cancela.
    fn wait_only_for(&self, next: Option<Arc<dyn WayBack>>) {
        if let Some(previous) = std::mem::replace(&mut *lock(&self.waiting), next) {
            previous.cancel();
        }
    }

    /// Si se seguía esperando esa vuelta, que desde ahora ya no se espera.
    fn no_longer_waits_for(&self, back: &Arc<dyn WayBack>) -> bool {
        lock(&self.waiting)
            .take_if(|current| Arc::ptr_eq(current, back))
            .is_some()
    }
}

fn still_kept(why: KeyringError) -> RoundError {
    RoundError::new(Situation::Unexpected, why.to_string())
}

fn until_it_expires(grant: &Grant) -> (AccessToken, SystemTime) {
    let lasts = grant.lasts.saturating_sub(MARGIN);
    (grant.access.clone(), SystemTime::now() + lasts)
}
