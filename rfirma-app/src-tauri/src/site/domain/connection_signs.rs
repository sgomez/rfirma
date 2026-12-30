//! Lo que delatan las conexiones del canal que se quedan sin petición, y la causa probable que se deduce de todas ellas; no observa el socket.

use std::collections::HashMap;

/// Una conexión del canal, distinta de cualquier otra del proceso.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionId(pub u64);

/// Cómo ha quedado una conexión del canal que no ha traído petición.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionSign {
    /// Acaba de abrirse.
    Opened,
    /// Se fue sin mandar un solo byte.
    LeftWithoutAByte,
    /// Completó el TLS y sigue abierta sin pedir nada.
    SilentAndOpen,
    /// Completó el TLS y se fue sin pedir nada.
    SilentAndGone,
    /// Rechazó el certificado del servidor local en el saludo TLS.
    CertificateRejected,
    /// No delata ninguna causa.
    Nothing,
}

/// Por qué es probable que no haya llegado la petición.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbableCause {
    /// El permiso de red local de un navegador Chromium.
    ChromiumPermission {
        /// Si el aviso del navegador sigue sin contestar.
        prompt_pending: bool,
    },
    /// El permiso de red local de Firefox.
    FirefoxPermission,
    /// El navegador no reconoce la CA local.
    LocalCaNotRecognised,
}

/// Las señales de las conexiones de una espera.
#[derive(Debug, Default)]
pub struct ConnectionSigns(HashMap<ConnectionId, ConnectionSign>);

impl ConnectionSigns {
    /// Apunta cómo ha quedado una conexión, si se abrió después del último olvido.
    pub fn note(&mut self, connection: ConnectionId, sign: ConnectionSign) {
        match sign {
            ConnectionSign::Opened => {
                self.0.insert(connection, sign);
            }
            ConnectionSign::Nothing => {
                self.0.remove(&connection);
            }
            _ => {
                if let Some(kept) = self.0.get_mut(&connection) {
                    *kept = sign;
                }
            }
        }
    }

    /// Olvida todas las conexiones abiertas hasta ahora, también las que aún no han dado señal.
    pub fn forget(&mut self) {
        self.0.clear();
    }

    /// La causa a la que apuntan todas las señales, si es una sola.
    pub fn probable_cause(&self) -> Option<ProbableCause> {
        let prompt_pending = self.gave(ConnectionSign::SilentAndOpen);
        let chromium = prompt_pending || self.gave(ConnectionSign::SilentAndGone);
        let firefox = self.gave(ConnectionSign::LeftWithoutAByte);
        let local_ca = self.gave(ConnectionSign::CertificateRejected);

        match (chromium, firefox, local_ca) {
            (true, false, false) => Some(ProbableCause::ChromiumPermission { prompt_pending }),
            (false, true, false) => Some(ProbableCause::FirefoxPermission),
            (false, false, true) => Some(ProbableCause::LocalCaNotRecognised),
            _ => None,
        }
    }

    fn gave(&self, sign: ConnectionSign) -> bool {
        self.0.values().any(|given| *given == sign)
    }
}
