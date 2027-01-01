//! La única traducción de las situaciones de la ronda a lo que ve la ventana (ADR-0009); ninguna llega a la sede.

use crate::crossing::Failure;
use crate::rounds::domain::error::{RoundError, Situation};

/// Clave del catálogo de cada situación.
pub fn situation_name(situation: Situation) -> &'static str {
    match situation {
        Situation::NotReadyToShare => "roundNotReadyToShare",
        Situation::NobodyInvited => "roundNobodyInvited",
        Situation::TooManySigners => "roundTooManySigners",
        Situation::DocumentTooLarge => "roundDocumentTooLarge",
        Situation::NoGoogleClient => "googleClientMissing",
        Situation::ClientNotDesktop => "googleClientNotDesktop",
        Situation::ClientFileInvalid => "googleClientFileInvalid",
        Situation::SessionNeeded => "googleSessionNeeded",
        Situation::LinkSharingForbidden => "driveLinkSharingForbidden",
        Situation::LinkMissing => "roundLinkMissing",
        Situation::LinkCut => "roundLinkCut",
        Situation::LinkGone => "roundLinkGone",
        Situation::NewerAppNeeded => "roundNeedsNewerApp",
        Situation::LinkLost => "roundLinkLost",
        Situation::KeyringClosed => "roundKeyringClosed",
        Situation::KeyringDenied => "keyringAccessDenied",
        Situation::Expired => "roundExpired",
        Situation::NoTurnsLeft => "roundNoTurnsLeft",
        Situation::NotSignedByAll => "roundNotSignedByAll",
        Situation::WhoIsSigning => "roundWhoIsSigning",
        Situation::Unreachable => "driveUnreachable",
        Situation::FolderOutOfReach => "driveFolderOutOfReach",
        Situation::Refused => "driveRefused",
        Situation::Unexpected => "unknown",
    }
}

impl From<RoundError> for Failure {
    fn from(error: RoundError) -> Self {
        Self::new(situation_name(error.situation()), error.detail())
    }
}

#[cfg(test)]
mod tests;
