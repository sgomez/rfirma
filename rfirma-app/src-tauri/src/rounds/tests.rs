use std::sync::Mutex;

use super::application::participant::tests::a_round_signed_by;
use super::domain::access::AccessToken;
use super::domain::remembered::RememberedRounds;
use super::ports::LinkKeeper;
use super::*;
use crate::identity::application::tests::an_rsa_certificate;
use crate::identity::domain::keyring::KeyringError;
use crate::lock;
use crate::memory_error::MemoryError;

#[derive(Default)]
struct InMemory(Mutex<RememberedRounds>);

impl RoundsMemory for InMemory {
    fn rounds(&self) -> RememberedRounds {
        lock(&self.0).clone()
    }

    fn update(&self, touch: &mut dyn FnMut(&mut RememberedRounds)) -> Result<(), MemoryError> {
        touch(&mut lock(&self.0));
        Ok(())
    }
}

struct KeepsNothing;

impl LinkKeeper for KeepsNothing {
    fn keep(&self, _: &str, _: &RoundLink) -> Result<(), KeyringError> {
        Ok(())
    }

    fn link(&self, _: &str) -> Result<Option<RoundLink>, KeyringError> {
        Ok(None)
    }

    fn forget(&self, _: &str) -> Result<(), KeyringError> {
        Ok(())
    }
}

struct NobodySignedIn;

impl DriveAccess for NobodySignedIn {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        Err(RoundError::new(Situation::SessionNeeded, "sin sesión"))
    }
}

/// Un equipo sin sesión de Google que recuerda esa ronda.
fn that_remembers(round: &OpenRound) -> RoundsRoot {
    let rounds = RoundsRoot {
        access: Arc::new(NobodySignedIn),
        drive: DriveService::of_google(),
        opened: OpenRounds::default(),
        remembered: Remembered::of(Arc::new(InMemory::default()), Arc::new(KeepsNothing)),
    };
    rounds.remembered.opened(round);
    rounds
}

fn is_yours(rounds: &RoundsRoot) -> bool {
    rounds.remembered.list()[0].is_organized_here()
}

#[test]
fn whoever_said_who_they_are_is_not_asked_again() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let round = a_round_signed_by(&[]);
    let rounds = that_remembers(&round);

    let before = rounds.participant(&round, Some(&ana), None);
    let chosen = rounds.participant(&round, None, Some(2));
    let after = rounds.participant(&round, Some(&luis), None);

    assert_eq!(before, Participant::Unknown);
    assert_eq!(chosen, Participant::ToSign(2));
    assert_eq!(after, Participant::ToSign(2));
    assert!(!is_yours(&rounds));
}

#[test]
fn being_the_only_one_left_is_not_remembered_as_said_by_the_person() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let another_ana = an_rsa_certificate("RUIZ GIL ANA");
    let round = a_round_signed_by(&[(1, &ana), (2, &another_ana)]);
    let rounds = that_remembers(&round);
    rounds.participant(&round, Some(&ana), None);

    let without_it = rounds.participant(&round, None, None);

    assert_eq!(without_it, Participant::ToSign(3));
    assert_eq!(
        rounds.remembered.person_in(&round.link.fingerprint()),
        Some(1)
    );
}

#[test]
fn the_organizer_is_recognized_by_the_certificate_and_stays_the_organizer() {
    let organizer = an_rsa_certificate("GIL LOPEZ MARTA");
    let round = a_round_signed_by(&[(0, &organizer)]);
    let rounds = that_remembers(&round);

    let signed = rounds.participant(&round, Some(&organizer), None);
    let choosing = rounds.participant(&round, None, Some(3));

    assert_eq!(signed, Participant::AlreadySigned(0));
    assert_eq!(choosing, Participant::ToSign(3));
    assert!(is_yours(&rounds));
}
