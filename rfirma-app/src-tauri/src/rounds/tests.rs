use std::sync::Mutex;

use super::application::participant::tests::a_round_signed_by;
use super::domain::remembered::RememberedRounds;
use super::ports::{LinkKeeper, RoundsMemory};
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

/// Un equipo con esa ronda abierta y recordada, y su asa.
fn with_open(round: OpenRound) -> (RoundsRoot, String) {
    let remembered = Remembered::of(Arc::new(InMemory::default()), Arc::new(KeepsNothing));
    let rounds = RoundsRoot::on_google(remembered);
    rounds.remembered.opened(&round);
    let (id, _) = rounds.opened.note(round);
    (rounds, id)
}

fn is_yours(rounds: &RoundsRoot) -> bool {
    rounds.remembered.list()[0].is_organized_here()
}

#[test]
fn whoever_said_who_they_are_is_not_asked_again() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let (rounds, id) = with_open(a_round_signed_by(&[]));

    let before = rounds.participant(&id, &ana, None);
    let chosen = rounds.participant(&id, &ana, Some(2));
    let after = rounds.participant(&id, &ana, None);
    let another = rounds.participant(&id, &luis, None);

    assert_eq!(before, Ok(Participant::Unknown));
    assert_eq!(chosen, Ok(Participant::ToSign(2)));
    assert_eq!(after, Ok(Participant::ToSign(2)));
    assert_eq!(another, Ok(Participant::ToSign(3)));
    assert!(!is_yours(&rounds));
}

#[test]
fn the_organizer_is_recognized_by_the_certificate_and_stays_the_organizer() {
    let organizer = an_rsa_certificate("GIL LOPEZ MARTA");
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let (rounds, id) = with_open(a_round_signed_by(&[(0, &organizer)]));

    let signed = rounds.participant(&id, &organizer, None);
    let with_another = rounds.participant(&id, &luis, None);

    assert_eq!(signed, Ok(Participant::AlreadySigned(0)));
    assert_eq!(with_another, Ok(Participant::ToSign(3)));
    assert!(is_yours(&rounds));
}
