use super::*;
use crate::identity::application::tests::an_rsa_certificate;
use crate::rounds::application::admission::tests::a_signature_of;
use crate::rounds::domain::invitation::Invitation;
use crate::rounds::domain::key::{RoundKey, RoundLink};
use crate::rounds::domain::settling::{Signed, Standing};
use crate::signing::domain::DocumentSignatures;

const ORGANIZER: &str = "GIL LOPEZ MARTA";

/// Una ronda de Marta, dos Anas Ruiz y Luis Peña, con las firmas de esos certificados, cada uno como quien se dice.
pub(in crate::rounds) fn a_round_signed_by(signed: &[(usize, &TokenCertificate)]) -> OpenRound {
    let organizer = an_rsa_certificate(ORGANIZER);
    let everybody = std::iter::once(&organizer).chain(signed.iter().map(|(_, who)| *who));
    let mut signed_at = vec![Some(0), None, None, None];
    for (at, (signer, _)) in signed.iter().enumerate() {
        signed_at[*signer] = Some(at + 1);
    }
    OpenRound {
        link: RoundLink {
            invitation: "1fake".to_owned(),
            key: RoundKey::generated().expect("hay aleatoriedad"),
        },
        invitation: Invitation {
            version: 1,
            document_name: "Contrato.pdf".to_owned(),
            sha256: String::new(),
            original: String::new(),
            signers: [ORGANIZER, "Ana Ruiz", "Ana Ruiz", "Luis Peña"]
                .map(str::to_owned)
                .to_vec(),
            organizer: Some(0),
            created_at: 1_000,
            reservation_seconds: 600,
            turns: Vec::new(),
        },
        standing: Standing {
            latest: Vec::new(),
            original_ends_at: 0,
            signed: signed
                .iter()
                .map(|(signer, _)| Signed {
                    signer: *signer,
                    turn: 0,
                    ends_at: 0,
                })
                .collect(),
            signing: None,
            free: None,
            awaits_a_signature: false,
            unwritten: None,
        },
        signatures: DocumentSignatures::new(everybody.map(a_signature_of).collect(), false),
        signed_at,
        read_at: 2_000,
    }
}

#[test]
fn whoever_the_person_says_they_are_wins_if_that_one_is_still_to_sign() {
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let round = a_round_signed_by(&[(1, &ana)]);

    for (chosen, expected) in [
        (2, Participant::ToSign(2)),
        (1, Participant::Unknown),
        (0, Participant::Unknown),
        (9, Participant::Unknown),
    ] {
        assert_eq!(
            participant_of(&round, Some(&luis), Some(chosen), None),
            expected
        );
    }
}

#[test]
fn a_certificate_that_already_signed_is_recognized_whatever_name_it_signed_under() {
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let round = a_round_signed_by(&[(2, &luis)]);

    for chosen in [None, Some(3)] {
        assert_eq!(
            participant_of(&round, Some(&luis), chosen, None),
            Participant::AlreadySigned(2)
        );
    }
}

#[test]
fn a_signature_that_was_in_the_document_before_the_round_is_not_of_the_round() {
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let mut round = a_round_signed_by(&[]);
    let organizers = round.signatures.signatures()[0].clone();
    round.signatures = DocumentSignatures::new(vec![organizers, a_signature_of(&luis)], false);

    assert_eq!(
        participant_of(&round, Some(&luis), None, None),
        Participant::Unknown
    );
}

#[test]
fn what_is_chosen_wins_over_what_was_remembered() {
    let round = a_round_signed_by(&[]);

    assert_eq!(
        participant_of(&round, None, Some(2), Some(3)),
        Participant::ToSign(2)
    );
}

#[test]
fn a_choice_that_already_signed_gives_way_to_what_was_remembered() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let round = a_round_signed_by(&[(1, &ana)]);

    assert_eq!(
        participant_of(&round, None, Some(1), Some(3)),
        Participant::ToSign(3)
    );
}

#[test]
fn the_only_one_left_to_sign_is_the_person() {
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let another_ana = an_rsa_certificate("RUIZ GIL ANA");
    let round = a_round_signed_by(&[(1, &ana), (2, &another_ana)]);

    assert_eq!(
        participant_of(&round, None, None, None),
        Participant::ToSign(3)
    );
    assert_eq!(
        participant_of(&round, Some(&luis), Some(1), Some(2)),
        Participant::ToSign(3)
    );
}

#[test]
fn nobody_is_the_person_once_everybody_has_signed() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let another_ana = an_rsa_certificate("RUIZ GIL ANA");
    let luis = an_rsa_certificate("PEÑA SOTO LUIS");
    let round = a_round_signed_by(&[(1, &ana), (2, &another_ana), (3, &luis)]);

    assert_eq!(
        participant_of(&round, None, Some(1), Some(2)),
        Participant::Unknown
    );
}

#[test]
fn a_certificate_with_the_name_of_somebody_in_the_list_does_not_choose_that_person() {
    let luis = an_rsa_certificate("PEÑA SOTO LUIS - 00000000T");

    assert_eq!(
        participant_of(&a_round_signed_by(&[]), Some(&luis), None, None),
        Participant::Unknown
    );
}
