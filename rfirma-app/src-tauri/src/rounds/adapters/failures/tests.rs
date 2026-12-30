use super::*;

#[test]
fn each_situation_reaches_the_window_under_its_own_name() {
    let names = [
        (Situation::NotReadyToShare, "roundNotReadyToShare"),
        (Situation::NobodyInvited, "roundNobodyInvited"),
        (Situation::TooManySigners, "roundTooManySigners"),
        (Situation::DocumentTooLarge, "roundDocumentTooLarge"),
        (Situation::NoGoogleClient, "googleClientMissing"),
        (Situation::SessionNeeded, "googleSessionNeeded"),
        (Situation::LinkSharingForbidden, "driveLinkSharingForbidden"),
        (Situation::Unreachable, "driveUnreachable"),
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
