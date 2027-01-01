//! Lo que puede salir mal en una ronda de firmas, por situaciones (ADR-0009); el detalle nunca lleva el enlace, un nombre ni una URL.

use std::fmt;

/// Situación en la que se queda una ronda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    /// El PDF no lleva una firma de la persona, o no admite más.
    NotReadyToShare,
    /// No queda nadie más por firmar.
    NobodyInvited,
    /// Más firmantes de los que admite una ronda.
    TooManySigners,
    /// Un PDF mayor de lo que admite una ronda.
    DocumentTooLarge,
    /// Esta compilación no lleva cliente de Google y no hay otro.
    NoGoogleClient,
    /// El fichero es de un cliente de Google que no es de aplicación de escritorio.
    ClientNotDesktop,
    /// El fichero no es el de un cliente de Google, o le falta algo.
    ClientFileInvalid,
    /// No hay sesión de Google, o ha dejado de valer.
    SessionNeeded,
    /// La cuenta no deja leer un fichero con el enlace.
    LinkSharingForbidden,
    /// Lo que se ha pegado no lleva ningún enlace.
    LinkMissing,
    /// Al enlace le falta un trozo, o lo que lleva no puede ser un enlace.
    LinkCut,
    /// El enlace no abre nada que valga: equivocado, cancelado o alterado, que desde fuera es lo mismo.
    LinkGone,
    /// La invitación es de un formato que este rFirma todavía no conoce.
    NewerAppNeeded,
    /// El llavero ya no tiene el enlace de una ronda recordada: hay que volver a pegarlo.
    LinkLost,
    /// El llavero no responde.
    KeyringClosed,
    /// La persona no ha dado acceso al llavero.
    KeyringDenied,
    /// La ronda ha caducado.
    Expired,
    /// Se han gastado todas las reservas de la ronda.
    NoTurnsLeft,
    /// Falta alguien por firmar.
    NotSignedByAll,
    /// No se sabe cuál de las personas de la ronda es.
    WhoIsSigning,
    /// Drive no contesta, o contesta que ahora no puede.
    Unreachable,
    /// La sesión de Google no alcanza la carpeta de una ronda que se sigue compartiendo.
    FolderOutOfReach,
    /// Drive ha dicho que no.
    Refused,
    /// El sistema no ha dado aleatoriedad o no se ha podido cifrar.
    Unexpected,
}

/// Fallo de una ronda con su situación y su detalle técnico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundError {
    situation: Situation,
    detail: String,
}

impl RoundError {
    /// Un fallo en esa situación.
    pub fn new(situation: Situation, detail: impl Into<String>) -> Self {
        Self {
            situation,
            detail: detail.into(),
        }
    }

    /// La situación clasificada.
    pub fn situation(&self) -> Situation {
        self.situation
    }

    /// El detalle técnico, sin traducir.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// El mismo detalle en otra situación.
    pub fn told_as(self, situation: Situation) -> Self {
        Self { situation, ..self }
    }

    /// El mismo fallo, con algo más que contar.
    pub fn adding(mut self, more: &str) -> Self {
        self.detail.push_str("; ");
        self.detail.push_str(more);
        self
    }
}

impl fmt::Display for RoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.situation, self.detail)
    }
}

impl std::error::Error for RoundError {}
