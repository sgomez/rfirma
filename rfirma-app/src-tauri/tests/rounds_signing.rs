//! Reservar, firmar y publicar en una ronda, con el adaptador HTTP de verdad contra un Drive falso que miente en sus respuestas y firmas escritas a mano (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;
#[path = "support/versions_by_hand.rs"]
mod versions_by_hand;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fake_drive::{Collision, Cut, GOOGLE_DATE};
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::{OpenRound, Outcome, Participant, RoundsRoot, Step};
use round_on_drive::{rounds_on, RoundOnDrive, GUESTS};
use versions_by_hand::{signed_over, ByHand};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const ANA: usize = 1;
const LUIS: usize = 2;
const DATE: &str = "2026-03-10T09";
const SEVEN_DAYS: u64 = 7 * 24 * 60 * 60;

fn the_original() -> Vec<u8> {
    signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER)
}

fn a_round() -> RoundOnDrive {
    RoundOnDrive::of(&the_original(), ORGANIZER)
}

fn signature_of(signer: usize, version: &[u8]) -> Vec<u8> {
    signed_over(version, DATE, GUESTS[signer - 1])
}

type Signs<'a> = &'a (dyn Fn(&[u8]) -> Result<Vec<u8>, RoundError> + Sync);

/// Una persona con la ronda abierta en su equipo.
struct Person {
    rounds: RoundsRoot,
    id: String,
    signer: usize,
}

impl Person {
    fn at(round: &RoundOnDrive, signer: usize) -> Self {
        Self::with(rounds_on(&round.drive), round, signer)
    }

    fn with(rounds: RoundsRoot, round: &RoundOnDrive, signer: usize) -> Self {
        let (id, _) = rounds
            .open(&round.link, &ByHand)
            .unwrap_or_else(|error| panic!("se abre: {error}"));
        Self { rounds, id, signer }
    }

    fn who(&self, round: &OpenRound) -> Participant {
        match round.has_signed(self.signer) {
            true => Participant::AlreadySigned(self.signer),
            false => Participant::ToSign(self.signer),
        }
    }

    fn signs_telling(
        &self,
        tell: &(dyn Fn(Step) + Sync),
        sign: Signs<'_>,
    ) -> Result<Outcome, RoundError> {
        let who = |round: &OpenRound| self.who(round);
        self.rounds.sign(&self.id, &ByHand, &who, tell, sign)
    }

    fn signs_doing(&self, at_the_pin: &(dyn Fn() + Sync)) -> Result<Outcome, RoundError> {
        self.signs_telling(&|_| {}, &|version| {
            at_the_pin();
            Ok(signature_of(self.signer, version))
        })
    }

    fn signs(&self) -> Result<Outcome, RoundError> {
        self.signs_doing(&|| {})
    }

    fn checks(&self) -> Result<Outcome, RoundError> {
        self.rounds.check_the_signature(&self.id, &ByHand)
    }

    fn sees(&self) -> Arc<OpenRound> {
        self.rounds.opened.get(&self.id).expect("sigue abierta")
    }
}

fn never_asked(_: &[u8]) -> Result<Vec<u8>, RoundError> {
    panic!("no se pide el PIN")
}

fn situation(outcome: Result<Outcome, RoundError>) -> Situation {
    outcome.expect_err("no sale").situation()
}

fn read_by_anyone(round: &RoundOnDrive) -> Arc<OpenRound> {
    Person::at(round, LUIS).sees()
}

/// Quién firma ahora y qué turno puede tomar cualquiera.
fn turn_in(round: &RoundOnDrive) -> (Option<usize>, Option<usize>) {
    let standing = &read_by_anyone(round).standing;
    let signing = standing.signing.as_ref().map(|signing| signing.signer);
    (signing, standing.free)
}

fn who_signed(round: &RoundOnDrive) -> Vec<usize> {
    let signed = &read_by_anyone(round).standing.signed;
    signed.iter().map(|signed| signed.signer).collect()
}

#[test]
fn a_guest_takes_the_turn_then_signs_then_sends_and_only_then_has_signed() {
    let round = a_round();
    let ana = Person::at(&round, ANA);
    let steps = Mutex::new(Vec::new());
    let before = round.drive.received().len();

    let outcome = ana.signs_telling(&|step| steps.lock().unwrap().push(step), &|version| {
        assert_eq!(turn_in(&round), (Some(ANA), None), "el turno es suyo");
        assert!(round.drive.now() >= GOOGLE_DATE + 10, "ha esperado");
        assert_eq!(version, the_original());
        Ok(signature_of(ANA, version))
    });

    assert_eq!(outcome, Ok(Outcome::Signed));
    assert_eq!(
        steps.into_inner().unwrap(),
        [Step::WaitingForTurn, Step::Signing, Step::Sending]
    );
    assert_eq!(who_signed(&round), [ANA]);
    assert_eq!(
        ana.sees().standing.latest,
        signature_of(ANA, &the_original())
    );
    for asked in &round.drive.received()[before..] {
        assert_eq!(asked.authorization, None, "{}", asked.path);
    }
    let sent = round.drive.content_of(&round.turn(0).signature.id);
    assert!(sent.starts_with(b"age-encryption.org/"));
}

#[test]
fn whoever_finds_someone_signing_is_told_who_and_until_when_and_writes_nothing() {
    let round = a_round();
    round.reserve(0, LUIS, &the_original(), 60);
    let ana = Person::at(&round, ANA);
    let before = round.drive.stored();

    let outcome = ana.signs_telling(&|_| {}, &never_asked);

    assert_eq!(outcome, Ok(Outcome::SomeoneElseIsSigning));
    assert_eq!(turn_in(&round).0, Some(LUIS));
    assert_eq!(ana.sees().turn_ends_at(), Some(GOOGLE_DATE - 60 + 660));
    assert_eq!(round.drive.stored(), before);
}

#[test]
fn cancelling_the_wait_leaves_the_turn_free_without_asking_the_pin() {
    let round = a_round();
    let ana = Person::at(&round, ANA);

    let outcome = ana.signs_telling(
        &|_| ana.rounds.stop_waiting(&ana.id).expect("está abierta"),
        &never_asked,
    );

    assert_eq!(outcome, Ok(Outcome::Cancelled));
    assert_eq!(turn_in(&round).0, None);
    assert_eq!(ana.signs(), Ok(Outcome::Signed), "se puede repetir");
}

#[test]
fn cancelling_with_the_reservation_already_written_releases_it() {
    let round = a_round();
    let mut rounds = rounds_on(&round.drive);
    let ana: Arc<Mutex<Option<Arc<Person>>>> = Arc::default();
    let (waiting, passes) = (Arc::clone(&ana), rounds.drive.wait.clone());
    rounds.drive.wait = Arc::new(move |time| {
        passes(time);
        if let Some(ana) = &*waiting.lock().unwrap() {
            ana.rounds.stop_waiting(&ana.id).expect("está abierta");
        }
    });
    let person = Arc::new(Person::with(rounds, &round, ANA));
    *ana.lock().unwrap() = Some(Arc::clone(&person));

    let outcome = person.signs_telling(&|_| {}, &never_asked);

    assert_eq!(outcome, Ok(Outcome::Cancelled));
    assert_eq!(turn_in(&round), (None, Some(1)));
}

#[test]
fn whoever_fails_to_sign_or_closes_the_pin_leaves_the_turn_free() {
    let round = a_round();
    let closed = RoundError::new(Situation::Unexpected, "PIN cancelado");

    let outcome = Person::at(&round, ANA).signs_telling(&|_| {}, &|_| Err(closed.clone()));

    assert_eq!(outcome, Err(closed));
    assert_eq!(turn_in(&round), (None, Some(1)));
    assert_eq!(Person::at(&round, LUIS).signs(), Ok(Outcome::Signed));
}

#[test]
fn an_abandoned_reservation_or_one_from_the_future_does_not_stop_anyone() {
    for seconds_ago in [661, -61] {
        let round = a_round();
        round.reserve(0, LUIS, &the_original(), seconds_ago);

        assert_eq!(Person::at(&round, ANA).signs(), Ok(Outcome::Signed));
        assert_eq!(who_signed(&round), [ANA]);
    }
}

#[test]
fn whoever_abandoned_their_own_reservation_does_not_wait_for_it() {
    let round = a_round();
    round.reserve(0, ANA, &the_original(), 60);

    assert_eq!(Person::at(&round, ANA).signs(), Ok(Outcome::Signed));
}

#[test]
fn whoever_takes_too_long_over_the_pin_sends_nothing_and_can_repeat() {
    let round = a_round();
    let ana = Person::at(&round, ANA);

    let outcome = ana.signs_doing(&|| round.drive.set_the_clock(round.drive.now() + 601));

    assert_eq!(outcome, Ok(Outcome::NotCounted));
    assert!(who_signed(&round).is_empty());
    assert_eq!(turn_in(&round), (None, Some(1)));
    assert_eq!(ana.signs(), Ok(Outcome::Signed));
}

#[test]
fn whoever_loses_the_turn_over_the_pin_is_told_and_does_not_disturb_the_other() {
    let round = a_round();
    let ana = Person::at(&round, ANA);

    let outcome = ana.signs_doing(&|| {
        round.drive.set_the_clock(round.drive.now() + 661);
        round.reserve(1, LUIS, &the_original(), -661);
    });

    assert_eq!(outcome, Ok(Outcome::NotCounted));
    assert_eq!(turn_in(&round).0, Some(LUIS));
}

#[test]
fn a_signature_that_arrives_after_another_reservation_is_discarded_and_told() {
    let round = a_round();
    let ana = Person::at(&round, ANA);
    let someone_reserves = |step| {
        if step == Step::Sending {
            round.reserve(1, LUIS, &the_original(), 0);
        }
    };

    let outcome = ana.signs_telling(&someone_reserves, &|version| Ok(signature_of(ANA, version)));

    assert_eq!(outcome, Ok(Outcome::NotCounted));
    assert_eq!(turn_in(&round).0, Some(LUIS));
}

#[test]
fn a_late_signature_is_not_told_as_signed_while_someone_may_be_reserving() {
    let round = Arc::new(a_round());
    let mut rounds = rounds_on(&round.drive);
    let (passes, other) = (rounds.drive.wait.clone(), Arc::clone(&round));
    let is_sent = Arc::new(Mutex::new(false));
    let sent = Arc::clone(&is_sent);
    rounds.drive.wait = Arc::new(move |time: Duration| {
        passes(time);
        if std::mem::take(&mut *sent.lock().unwrap()) {
            other.reserve(1, LUIS, &the_original(), -700);
        }
    });
    let ana = Person::with(rounds, &round, ANA);
    let the_upload_takes_long = |step| {
        if step == Step::Sending {
            round.drive.set_the_clock(round.drive.now() + 661);
            *is_sent.lock().unwrap() = true;
        }
    };

    let outcome = ana.signs_telling(&the_upload_takes_long, &|version| {
        Ok(signature_of(ANA, version))
    });

    assert_eq!(outcome, Ok(Outcome::NotCounted));
    assert_eq!(turn_in(&round).0, Some(LUIS));
}

#[test]
fn a_cut_while_sending_is_not_known_until_it_is_checked() {
    for (cut, truth) in [
        (Cut::AfterStoring, Outcome::Signed),
        (Cut::BeforeStoring, Outcome::NotCounted),
    ] {
        let round = a_round();
        let ana = Person::at(&round, ANA);
        round
            .drive
            .cut_on_upload_to(&round.turn(0).signature.id, cut);

        assert_eq!(ana.signs(), Ok(Outcome::Unknown), "{cut:?}");
        assert_eq!(situation(ana.checks()), Situation::Unreachable);
        round.drive.answers(true);
        assert_eq!(ana.checks(), Ok(truth), "{cut:?}");

        let is_signed = truth == Outcome::Signed;
        assert_eq!(who_signed(&round).contains(&ANA), is_signed);
        assert_eq!(turn_in(&round), (None, Some(1)), "nadie espera por ella");
        assert_eq!(ana.signs(), Ok(Outcome::Signed));
        assert_eq!(who_signed(&round), [ANA]);
    }
}

#[test]
fn without_connection_before_sending_nothing_is_signed_and_it_is_not_a_doubt() {
    let round = a_round();
    let ana = Person::at(&round, ANA);

    let outcome = ana.signs_doing(&|| round.drive.answers(false));

    assert_eq!(situation(outcome), Situation::Unreachable);
    round.drive.answers(true);
    assert!(who_signed(&round).is_empty());
    assert_eq!(ana.signs(), Ok(Outcome::Signed));
}

#[test]
fn a_cut_after_reserving_leaves_the_turn_free() {
    let round = Arc::new(a_round());
    let mut rounds = rounds_on(&round.drive);
    let (passes, other) = (rounds.drive.wait.clone(), Arc::clone(&round));
    rounds.drive.wait = Arc::new(move |time: Duration| {
        passes(time);
        other.drive.misses_the_next();
    });
    let ana = Person::with(rounds, &round, ANA);

    let outcome = ana.signs_telling(&|_| {}, &never_asked);

    assert_eq!(situation(outcome), Situation::Unreachable);
    assert_eq!(turn_in(&round), (None, Some(1)));
}

#[test]
fn whoever_has_already_signed_does_not_sign_twice() {
    let round = a_round();
    let ana = Person::at(&round, ANA);
    assert_eq!(ana.signs(), Ok(Outcome::Signed));
    let before = round.drive.stored();

    let again = ana.signs_telling(&|_| {}, &never_asked);

    assert_eq!(again, Ok(Outcome::Signed));
    assert_eq!(round.drive.stored(), before);
}

#[test]
fn a_round_that_admits_no_signature_says_why() {
    let expired = a_round();
    let late = Person::at(&expired, ANA);
    expired.drive.set_the_clock(GOOGLE_DATE + SEVEN_DAYS);
    let spent = a_round();
    for turn in 0..spent.invitation().turns.len() {
        spent.drive.burn(&spent.turn(turn).reservation.id);
    }
    let nobody = Person::at(&a_round(), ANA);
    let unknown = nobody.rounds.sign(
        &nobody.id,
        &ByHand,
        &|_| Participant::Unknown,
        &|_| {},
        &never_asked,
    );

    assert_eq!(situation(late.signs()), Situation::Expired);
    let left_without_turns = Person::at(&spent, ANA).signs();
    assert_eq!(situation(left_without_turns), Situation::NoTurnsLeft);
    assert_eq!(situation(unknown), Situation::WhoIsSigning);
}

/// Insiste como quien pulsa «Firmar» hasta que se le dice que ha firmado, y entonces su firma tiene que estar.
fn insists(round: &RoundOnDrive, signer: usize) {
    let person = Person::at(round, signer);
    for _ in 0..500 {
        let outcome = person
            .signs()
            .unwrap_or_else(|error| panic!("{signer}: {error}"));
        if outcome == Outcome::Signed {
            assert!(
                who_signed(round).contains(&signer),
                "a {signer} se le miente"
            );
            return;
        }
    }
    panic!("{signer} no consigue firmar");
}

#[test]
fn nobody_is_told_a_lie_when_two_people_reserve_at_once() {
    for collision in [Collision::Win, Collision::Burn, Collision::Late] {
        let round = a_round();
        let contested = round.turn(0).reservation.id;
        round.drive.collide_on(&contested, collision, 2);

        std::thread::scope(|scope| {
            for signer in [ANA, LUIS] {
                let round = &round;
                scope.spawn(move || insists(round, signer));
            }
        });

        let done = read_by_anyone(&round);
        assert!(done.pending().is_empty(), "{collision:?}");
        assert_eq!(done.signatures.count(), 3, "{collision:?}");
    }
}

#[tokio::test]
async fn a_round_is_signed_from_an_async_command() {
    assert_eq!(Person::at(&a_round(), ANA).signs(), Ok(Outcome::Signed));
}
