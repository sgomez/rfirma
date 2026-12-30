//! Las señales de las conexiones sin petición que guarda el trámite mientras espera a su navegador.

use crate::site::domain::connection_signs::{ConnectionId, ConnectionSign};

use super::LiveErrand;

impl LiveErrand {
    /// Apunta cómo ha quedado una conexión del canal que no ha traído petición.
    pub fn connection_gave(&self, connection: ConnectionId, sign: ConnectionSign) {
        crate::lock(&self.signs).note(connection, sign);
    }

    pub(super) fn forget_the_signs(&self) {
        crate::lock(&self.signs).forget();
    }
}
