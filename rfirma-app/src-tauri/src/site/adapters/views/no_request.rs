//! Por qué no hay petición de la sede, tal como cruza a su ventana: la falta de canal y la causa probable de que no llegue.

use serde::Serialize;

use crate::crossing::crossing;
use crate::site::application::errand::NoChannel;
use crate::site::domain::connection_signs::ProbableCause;

crossing! {
    /// Causa por la que no hay canal de comunicación con la sede.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum NoChannelView {
        /// No se pudo abrir el puerto local.
        ChannelNotOpened,
        /// La entidad emisora local no está instalada.
        LocalCaMissing,
    }
}

impl From<NoChannel> for NoChannelView {
    fn from(reason: NoChannel) -> Self {
        match reason {
            NoChannel::ChannelNotOpened => Self::ChannelNotOpened,
            NoChannel::LocalCaMissing => Self::LocalCaMissing,
        }
    }
}

crossing! {
    /// Por qué es probable que no haya llegado la petición de la sede.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(tag = "kind", rename_all = "camelCase")]
    pub enum ProbableCauseView {
        /// El permiso de red local de un navegador Chromium.
        #[serde(rename_all = "camelCase")]
        ChromiumPermission {
            /// Si el aviso del navegador sigue sin contestar.
            prompt_pending: bool,
        },
        /// El permiso de red local de Firefox.
        FirefoxPermission,
        /// El navegador no reconoce la CA local.
        LocalCaNotRecognised,
    }
}

impl From<ProbableCause> for ProbableCauseView {
    fn from(cause: ProbableCause) -> Self {
        match cause {
            ProbableCause::ChromiumPermission { prompt_pending } => {
                Self::ChromiumPermission { prompt_pending }
            }
            ProbableCause::FirefoxPermission => Self::FirefoxPermission,
            ProbableCause::LocalCaNotRecognised => Self::LocalCaNotRecognised,
        }
    }
}
