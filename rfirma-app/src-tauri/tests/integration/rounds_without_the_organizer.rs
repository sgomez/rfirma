//! Una ronda que quien organiza no firma, con el adaptador HTTP de verdad contra un Drive falso, la memoria de verdad en una carpeta temporal y un llavero en memoria (grada B, ADR-0014).

use crate::support::fake_drive::{Behaviour, FakeDrive};
use crate::support::round_machine::{
    check, only_one, open, organized_on, signs as signs_by_hand, the_original, who_signed, Machine,
    ANA,
};
use crate::support::round_memory::FakeKeyring;
use crate::support::round_on_drive::{RoundOnDrive, DOCUMENT, GUESTS};
use crate::support::versions_by_hand::{signed_over, ByHand};
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::rounds::domain::error::{RoundError, Situation};
use rfirma_lib::rounds::domain::remembered::RoundStatus;
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::{Outcome, Participant, RoundsRoot};

const UNSIGNED: &[u8] = b"%PDF-1.7 el acta\n";

/// La ronda de ese PDF que organiza este equipo, sin firmarla.
fn created_by(rounds: &RoundsRoot, drive: FakeDrive, pdf: &[u8], guests: &[&str]) -> RoundOnDrive {
    let guests: Vec<_> = guests.iter().copied().map(str::to_owned).collect();
    let round = NewRound::of(pdf, DOCUMENT, None, &guests).expect("cabe");
    let created = rounds
        .create(&round, &|_| {})
        .unwrap_or_else(|error| panic!("la ronda se crea: {error}"));
    let link = created.link.to_string();
    RoundOnDrive { drive, link }
}

fn created_on(machine: &Machine, pdf: &[u8], guests: &[&str]) -> RoundOnDrive {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    created_by(&machine.started(&drive), drive, pdf, guests)
}

fn who_is_it(rounds: &RoundsRoot, id: &str, chosen: Option<usize>) -> Participant {
    let round = rounds.opened.get(id).expect("está abierta");
    rounds.participant(&round, None, chosen)
}

fn signs(rounds: &RoundsRoot, id: &str, chosen: Option<usize>) -> Result<Outcome, RoundError> {
    rounds.sign(
        id,
        &ByHand,
        &|round| rounds.participant(round, None, chosen),
        &|_| {},
        &|version| {
            let name = GUESTS[chosen.unwrap_or_default()];
            Ok(signed_over(version, "2026-03-10T09", name))
        },
    )
}

/// Otra persona, en su equipo, abre la ronda y la firma.
fn a_guest_signs(round: &RoundOnDrive, chosen: Option<usize>) {
    let rounds = Machine::new().started(&round.drive);
    let id = open(&rounds, round);
    assert_eq!(signs(&rounds, &id, chosen), Ok(Outcome::Signed));
}

fn saved(rounds: &RoundsRoot, id: &str) -> Result<Vec<u8>, RoundError> {
    rounds.save_signed_by_all(id, &ByHand, |_, pdf| Ok(pdf.to_vec()))
}

#[test]
fn a_single_guest_signs_without_saying_who_they_are_and_the_organizer_saves_it() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &GUESTS[..1]);
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    assert_eq!(
        saved(&rounds, &id).map_err(|error| error.situation()),
        Err(Situation::NotSignedByAll)
    );

    a_guest_signs(&round, None);

    let signed = signed_over(UNSIGNED, "2026-03-10T09", GUESTS[0]);
    assert_eq!(saved(&rounds, &id), Ok(signed));
    assert_eq!(only_one(&rounds).status(), RoundStatus::SignedByAll);
}

#[test]
fn nobody_has_signed_when_it_is_created_even_if_the_document_had_signatures() {
    let signed_by_a_guest_before = signed_over(UNSIGNED, "2026-03-10T08", GUESTS[0]);
    for pdf in [UNSIGNED.to_vec(), the_original(), signed_by_a_guest_before] {
        let machine = Machine::new();
        let round = created_on(&machine, &pdf, &GUESTS);
        let rounds = machine.started(&round.drive);
        assert_eq!(only_one(&rounds).missing(), 2);

        let id = open(&rounds, &round);

        let opened = rounds.opened.get(&id).expect("está abierta");
        assert_eq!(opened.invitation.signers, GUESTS);
        assert_eq!(opened.pending(), [0, 1]);
        assert_eq!(opened.signed_at, [None, None]);
        assert_eq!(only_one(&rounds).missing(), 2);
    }
}

#[test]
fn all_the_guests_sign_in_turn_and_the_organizer_saves_it() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &GUESTS);

    a_guest_signs(&round, Some(1));
    a_guest_signs(&round, None);

    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);
    let first = signed_over(UNSIGNED, "2026-03-10T09", GUESTS[1]);
    let last = signed_over(&first, "2026-03-10T09", GUESTS[0]);
    assert_eq!(saved(&rounds, &id), Ok(last));
}

#[test]
fn ten_guests_fit_and_open_and_eleven_do_not() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &["Ana Ruiz"; 10]);

    let id = open(&machine.started(&round.drive), &round);

    assert!(!id.is_empty());
    let eleven = vec!["Ana Ruiz".to_owned(); 11];
    let refused = NewRound::of(UNSIGNED, DOCUMENT, None, &eleven).err();
    assert_eq!(
        refused.map(|error| error.situation()),
        Some(Situation::TooManySigners)
    );
}

#[test]
fn without_guests_there_is_no_round() {
    let nobody = NewRound::of(UNSIGNED, DOCUMENT, None, &["  ".to_owned()]).err();

    assert_eq!(
        nobody.map(|error| error.situation()),
        Some(Situation::NobodyInvited)
    );
}

#[test]
fn after_restarting_it_is_still_of_this_computer() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &GUESTS);
    let rounds = machine.started(&round.drive);
    let id = only_one(&rounds).id;

    assert!(only_one(&rounds).is_organized_here());
    assert!(rounds.forget(&id).is_err());
    let again = rounds.share_again(&id).expect("se vuelve a dar");
    assert_eq!(again.link.to_string(), round.link);
    a_guest_signs(&round, Some(1));
    assert_eq!(who_signed(check(&rounds)), [GUESTS[1]]);
    rounds.stop_sharing(&id).expect("se deja de compartir");
    assert!(rounds.remembered.list().is_empty());
}

#[test]
fn in_the_list_it_waits_for_others_and_never_for_the_organizer() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &GUESTS);
    let rounds = machine.started(&round.drive);
    assert_eq!(only_one(&rounds).status(), RoundStatus::AwaitsOthers);

    a_guest_signs(&round, Some(0));
    check(&rounds);

    let listed = only_one(&rounds);
    assert_eq!(listed.status(), RoundStatus::AwaitsOthers);
    assert_eq!(listed.missing(), 1);
}

#[test]
fn the_organizer_is_nobody_even_if_one_signature_is_missing_and_cannot_sign() {
    let machine = Machine::new();
    let round = created_on(&machine, UNSIGNED, &GUESTS[..1]);
    let rounds = machine.started(&round.drive);
    let id = open(&rounds, &round);

    assert_eq!(who_is_it(&rounds, &id, None), Participant::NotASigner);
    assert_eq!(who_is_it(&rounds, &id, Some(0)), Participant::NotASigner);
    assert!(signs(&rounds, &id, Some(0)).is_err());

    assert_eq!(only_one(&rounds).status(), RoundStatus::AwaitsOthers);
    let opened = rounds.opened.get(&id).expect("está abierta");
    assert!(opened.standing.signing.is_none());
}

#[test]
fn without_a_keyring_it_is_of_this_computer_until_rfirma_closes() {
    let machine = Machine {
        keyring: FakeKeyring::absent(),
        ..Machine::new()
    };
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let rounds = machine.started(&drive);
    let round = created_by(&rounds, drive, UNSIGNED, &GUESTS[..1]);

    let id = open(&rounds, &round);
    assert_eq!(who_is_it(&rounds, &id, None), Participant::NotASigner);

    let restarted = machine.started(&round.drive);
    open(&restarted, &round);
    assert_eq!(who_is_it(&restarted, &id, None), Participant::ToSign(0));
}

#[test]
fn if_the_keyring_answers_later_opening_it_remembers_whose_it_is() {
    let machine = Machine {
        keyring: FakeKeyring::absent(),
        ..Machine::new()
    };
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let rounds = machine.started(&drive);
    let round = created_by(&rounds, drive, UNSIGNED, &GUESTS);
    machine.keyring.fail_with(None);

    open(&rounds, &round);

    assert!(only_one(&machine.started(&round.drive)).is_organized_here());
}

#[test]
fn whoever_only_has_the_link_is_a_guest_like_any_other() {
    let round = created_on(&Machine::new(), UNSIGNED, &GUESTS);
    let rounds = Machine::new().started(&round.drive);

    let id = open(&rounds, &round);

    assert_eq!(who_is_it(&rounds, &id, None), Participant::Unknown);
    assert!(!only_one(&rounds).is_organized_here());
    assert_eq!(only_one(&rounds).status(), RoundStatus::AwaitsThePerson);
}

/// Deja la única ronda del equipo como la apuntaba rFirma antes de poder organizar sin firmar.
fn remembered_as_before(machine: &Machine, id: &str, person: Option<usize>) {
    let before = serde_json::json!({
        "version": 1,
        "rounds": [{
            "id": id,
            "document_name": DOCUMENT,
            "signers": 3,
            "organizer": 0,
            "person": person,
            "expires_at": 1_773_738_000,
            "last": { "signed": [0], "expired": false, "shared": true },
            "news": false,
        }],
    });
    let file = Paths::under(machine.home.path()).rounds_file();
    assert!(file.exists());
    std::fs::write(file, before.to_string()).expect("se escribe");
}

#[test]
fn those_remembered_before_still_open_and_are_of_whoever_signed_as_organizer() {
    for (person, yours) in [(Some(0), true), (Some(ANA), false), (None, false)] {
        let machine = Machine::new();
        let round = organized_on(&machine);
        let id = only_one(&machine.started(&round.drive)).id;
        remembered_as_before(&machine, &id, person);
        signs_by_hand(&round, 0, ANA, &the_original());

        let rounds = machine.started(&round.drive);

        assert_eq!(only_one(&rounds).is_organized_here(), yours);
        assert!(rounds.open_again(&id, &ByHand).is_ok());
        assert_eq!(only_one(&rounds).missing(), 1);
        assert_eq!(rounds.forget(&id).is_err(), yours);
    }
}
