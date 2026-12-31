use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::application::participant::tests::a_round_signed_by;
use super::domain::access::AccessToken;
use super::domain::remembered::RememberedRounds;
use super::domain::round::LARGEST_DOCUMENT;
use super::ports::LinkKeeper;
use super::*;
use crate::identity::application::tests::an_rsa_certificate;
use crate::identity::domain::keyring::KeyringError;
use crate::lock;
use crate::memory_error::MemoryError;
use crate::signing::domain::bridge::BridgeError;
use crate::signing::domain::DocumentSignatures;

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

/// Un equipo sin sesión de Google que no recuerda ninguna ronda.
fn that_remembers_nothing() -> RoundsRoot {
    RoundsRoot {
        access: Arc::new(NobodySignedIn),
        drive: DriveService::of_google(),
        opened: OpenRounds::default(),
        remembered: Remembered::of(Arc::new(InMemory::default()), Arc::new(KeepsNothing)),
    }
}

/// Un equipo sin sesión de Google que recuerda esa ronda.
fn that_remembers(round: &OpenRound) -> RoundsRoot {
    let rounds = that_remembers_nothing();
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

/// Un puente que no ve ninguna firma y contesta eso al comparar el PDF consigo mismo.
struct ComparesAs(VersionExtension);

impl PreviousSignaturesEngine for ComparesAs {
    fn previous_signatures(&self, _: &str) -> Result<DocumentSignatures, BridgeError> {
        Ok(DocumentSignatures::default())
    }
}

impl VersionExtensionEngine for ComparesAs {
    fn version_extension(&self, one: &str, other: &str) -> Result<VersionExtension, BridgeError> {
        assert_eq!(one, other);
        Ok(self.0)
    }
}

#[test]
fn a_document_whose_signatures_would_not_count_is_not_shared() {
    let organizer_when = |compared| {
        let nobody = Ownership {
            certificates: &[],
            just_signed: false,
        };
        organizer_of(b"%PDF-1.7\n", &ComparesAs(compared), nobody).expect("contesta")
    };

    assert_eq!(
        organizer_when(VersionExtension::NotOneMoreSignature),
        Some(Organizer::WithoutSigning)
    );
    assert_eq!(organizer_when(VersionExtension::NotComparable), None);
}

#[test]
fn what_would_be_shared_comes_with_its_size_and_the_largest_one() {
    let fitting = b"%PDF-1.7\n".to_vec();
    let mut too_large = fitting.clone();
    too_large.resize(LARGEST_DOCUMENT + 1, b' ');

    for (pdf, just_signed) in [(&fitting, true), (&fitting, false), (&too_large, false)] {
        let ownership = Ownership {
            certificates: &[],
            just_signed,
        };
        let engine = ComparesAs(VersionExtension::NotOneMoreSignature);
        let sharing = sharing_of(pdf, &engine, ownership)
            .expect("contesta")
            .expect("se puede compartir");

        assert_eq!(sharing.bytes, pdf.len());
        assert_eq!(sharing.largest, LARGEST_DOCUMENT);
    }
}

#[test]
fn a_large_pdf_that_takes_no_more_signatures_is_just_not_shared() {
    let pdf = vec![b' '; LARGEST_DOCUMENT + 1];
    let nobody = Ownership {
        certificates: &[],
        just_signed: false,
    };

    let sharing = sharing_of(
        &pdf,
        &ComparesAs(VersionExtension::NotOneMoreSignature),
        nobody,
    );

    assert_eq!(sharing.expect("contesta"), None);
}

struct NothingToJudge;

impl VersionReader for NothingToJudge {
    fn signatures(&self, _: &[u8]) -> Result<DocumentSignatures, RoundError> {
        unreachable!("no hay ninguna ronda")
    }

    fn extends(&self, _: &[u8], _: &[u8]) -> Result<bool, RoundError> {
        unreachable!("no hay ninguna ronda")
    }
}

#[test]
fn two_checks_at_once_are_the_same_one() {
    let rounds = that_remembers_nothing();
    let started = AtomicUsize::new(0);
    let check = || {
        rounds.check(&NothingToJudge, &|moment| {
            if matches!(moment, CheckMoment::Started) {
                started.fetch_add(1, Ordering::SeqCst);
                while rounds.remembered.checking.joined() < 2 && started.load(Ordering::SeqCst) < 2
                {
                    std::thread::yield_now();
                }
            }
        })
    };

    let (one, other) = std::thread::scope(|threads| {
        let (one, other) = (threads.spawn(check), threads.spawn(check));
        (one.join().expect("acaba"), other.join().expect("acaba"))
    });

    assert!(Arc::ptr_eq(&one, &other));
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert_eq!(rounds.remembered.checking.joined(), 0);
}
