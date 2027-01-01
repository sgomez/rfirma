use super::*;

#[test]
fn each_situation_reaches_the_window_under_its_own_name() {
    let names = [
        (Situation::NotReadyToShare, "roundNotReadyToShare"),
        (Situation::NobodyInvited, "roundNobodyInvited"),
        (Situation::TooManySigners, "roundTooManySigners"),
        (Situation::DocumentTooLarge, "roundDocumentTooLarge"),
        (Situation::NoGoogleClient, "googleClientMissing"),
        (Situation::ClientNotDesktop, "googleClientNotDesktop"),
        (Situation::ClientFileInvalid, "googleClientFileInvalid"),
        (Situation::SessionNeeded, "googleSessionNeeded"),
        (Situation::LinkSharingForbidden, "driveLinkSharingForbidden"),
        (Situation::LinkMissing, "roundLinkMissing"),
        (Situation::LinkCut, "roundLinkCut"),
        (Situation::LinkGone, "roundLinkGone"),
        (Situation::NewerAppNeeded, "roundNeedsNewerApp"),
        (Situation::LinkLost, "roundLinkLost"),
        (Situation::KeyringClosed, "roundKeyringClosed"),
        (Situation::KeyringDenied, "keyringAccessDenied"),
        (Situation::Expired, "roundExpired"),
        (Situation::NoTurnsLeft, "roundNoTurnsLeft"),
        (Situation::NotSignedByAll, "roundNotSignedByAll"),
        (Situation::WhoIsSigning, "roundWhoIsSigning"),
        (Situation::Unreachable, "driveUnreachable"),
        (Situation::FolderOutOfReach, "driveFolderOutOfReach"),
        (Situation::Refused, "driveRefused"),
        (Situation::Unexpected, "unknown"),
    ];

    for (situation, name) in names {
        assert_eq!(
            Failure::from(RoundError::new(situation, "detalle")),
            Failure::new(name, "detalle")
        );
    }
}
