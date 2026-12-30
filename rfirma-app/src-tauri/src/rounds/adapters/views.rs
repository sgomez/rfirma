//! Los tipos de la ronda de firmas que cruzan a la ventana: lo creado, el avance y cómo está la sesión de Google, sin ningún *token* (ADR-0011).

use serde::Serialize;

use crate::crossing::crossing;
use crate::rounds::domain::google::SessionState;
use crate::rounds::domain::round::{CreatedRound, Progress};

crossing! {
    /// Una ronda recién creada.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct CreatedRoundView {
        /// El enlace que va en el mensaje, el mismo para todos.
        pub link: String,
        /// Hasta cuándo sirve, en segundos desde 1970.
        pub expires_at: u64,
    }
}

impl From<CreatedRound> for CreatedRoundView {
    fn from(round: CreatedRound) -> Self {
        Self {
            link: round.link.to_string(),
            expires_at: round.expires_at,
        }
    }
}

crossing! {
    /// Cuánto va hecho de la creación de una ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundProgressView {
        /// Los pasos ya hechos.
        pub done: usize,
        /// Los que son en total.
        pub total: usize,
    }
}

impl From<Progress> for RoundProgressView {
    fn from(progress: Progress) -> Self {
        Self {
            done: progress.done,
            total: progress.total,
        }
    }
}

crossing! {
    /// Cómo está la sesión de Google de quien organiza.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum GoogleSessionView {
        /// Sin cliente de Google: no se pueden crear rondas.
        NoClient,
        /// Sin sesión.
        SignedOut,
        /// Iniciada y guardada.
        SignedIn,
        /// Iniciada, y se cierra al salir de rFirma.
        SignedInUntilExit,
    }
}

impl From<SessionState> for GoogleSessionView {
    fn from(state: SessionState) -> Self {
        match state {
            SessionState::NoClient => Self::NoClient,
            SessionState::SignedOut => Self::SignedOut,
            SessionState::SignedIn => Self::SignedIn,
            SessionState::SignedInUntilExit => Self::SignedInUntilExit,
        }
    }
}
