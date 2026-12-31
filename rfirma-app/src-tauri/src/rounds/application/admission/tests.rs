use super::*;
use crate::identity::application::tests::a_usable_certificate;
use crate::identity::domain::holder::{common_name_of, holder_of};
use crate::signing::domain::{DocumentSignature, SignatureStandard, Validity};

pub(in crate::rounds::application) fn a_signature_of(
    certificate: &TokenCertificate,
) -> DocumentSignature {
    DocumentSignature {
        name: holder_of(certificate.subject().as_deref()).0,
        id_number: String::new(),
        organization_identifier: None,
        organization_name: None,
        issuer: common_name_of(certificate.issuer().as_deref()),
        certificate_subject: String::new(),
        certificate_issuer: String::new(),
        certificate_serial_number: certificate.serial_number().expect("tiene numero de serie"),
        certificate_valid_from: None,
        certificate_valid_until: None,
        signature_algorithm: None,
        profile: None,
        signing_time: None,
        validity: Validity::Valid,
        validity_reason: None,
        signing_date: None,
        closes_document: false,
        countersignatures: Vec::new(),
    }
}

fn a_foreign_signature() -> DocumentSignature {
    DocumentSignature {
        name: "OTRA PERSONA".to_owned(),
        certificate_serial_number: "42".to_owned(),
        ..a_signature_of(&a_usable_certificate("mio"))
    }
}

fn signed_by(signatures: Vec<DocumentSignature>) -> DocumentSignatures {
    DocumentSignatures::new(signatures, false)
}

fn seen_with(certificates: &[TokenCertificate]) -> Ownership<'_> {
    Ownership {
        certificates,
        just_signed: false,
    }
}

#[test]
fn whoever_signed_with_a_certificate_of_theirs_organizes_under_its_holder_name() {
    let mine = a_usable_certificate("mio");
    let signatures = signed_by(vec![a_foreign_signature(), a_signature_of(&mine)]);

    assert_eq!(
        organizer_of(&signatures, seen_with(std::slice::from_ref(&mine))),
        Some(Organizer::Signing(holder_of(mine.subject().as_deref()).0))
    );
}

#[test]
fn a_document_the_person_has_not_signed_is_organized_without_signing() {
    let mine = a_usable_certificate("mio");

    for signatures in [vec![], vec![a_foreign_signature()]] {
        assert_eq!(
            organizer_of(
                &signed_by(signatures),
                seen_with(std::slice::from_ref(&mine))
            ),
            Some(Organizer::WithoutSigning)
        );
    }
}

#[test]
fn the_same_serial_number_from_another_authority_is_somebody_else() {
    let mine = a_usable_certificate("mio");
    let theirs = DocumentSignature {
        issuer: "Otra autoridad".to_owned(),
        ..a_signature_of(&mine)
    };

    assert_eq!(
        organizer_of(&signed_by(vec![theirs]), seen_with(&[mine])),
        Some(Organizer::WithoutSigning)
    );
}

#[test]
fn what_was_just_signed_counts_even_with_the_card_already_out_of_the_reader() {
    let signatures = signed_by(vec![
        a_foreign_signature(),
        DocumentSignature {
            name: "MI NOMBRE".to_owned(),
            ..a_foreign_signature()
        },
    ]);
    let just_signed = Ownership {
        certificates: &[],
        just_signed: true,
    };

    assert_eq!(
        organizer_of(&signatures, just_signed),
        Some(Organizer::Signing("MI NOMBRE".to_owned()))
    );
}

#[test]
fn a_document_that_admits_no_more_signatures_is_not_offered() {
    let mine = a_usable_certificate("mio");

    for signature in [a_signature_of(&mine), a_foreign_signature()] {
        let signatures = signed_by(vec![signature]).closed_to_signing(true);
        let mine = std::slice::from_ref(&mine);
        assert_eq!(organizer_of(&signatures, seen_with(mine)), None);
    }
}

#[test]
fn an_expired_signature_is_no_obstacle_and_an_invalid_one_is() {
    let mine = a_usable_certificate("mio");
    let after = |validity| {
        let earlier = DocumentSignature {
            validity,
            ..a_foreign_signature()
        };
        organizer_of(
            &signed_by(vec![earlier, a_signature_of(&mine)]),
            seen_with(std::slice::from_ref(&mine)),
        )
    };

    assert!(after(Validity::Expired).is_some());
    assert_eq!(after(Validity::Invalid), None);
}

#[test]
fn an_invalid_signature_of_somebody_else_is_an_obstacle_without_signing_too() {
    let signatures = signed_by(vec![DocumentSignature {
        validity: Validity::Invalid,
        ..a_foreign_signature()
    }]);

    assert_eq!(organizer_of(&signatures, seen_with(&[])), None);
}

#[test]
fn it_is_created_the_way_the_person_has_seen_and_no_other() {
    let signing = || Some(Organizer::Signing("MI NOMBRE".to_owned()));
    let asked = |organizer, signing| {
        organizer_as_asked(organizer, signing).map_err(|error| error.situation())
    };

    assert_eq!(asked(signing(), true), Ok(Some("MI NOMBRE".to_owned())));
    assert_eq!(asked(signing(), false), Ok(None));
    assert_eq!(asked(Some(Organizer::WithoutSigning), false), Ok(None));
    for (organizer, signing) in [
        (Some(Organizer::WithoutSigning), true),
        (None, true),
        (None, false),
    ] {
        assert_eq!(asked(organizer, signing), Err(Situation::NotReadyToShare));
    }
}

#[test]
fn only_pades_can_be_a_round() {
    let mine = a_usable_certificate("mio");
    let signatures = signed_by(vec![a_signature_of(&mine)]).in_format(SignatureStandard::Cades);

    assert_eq!(organizer_of(&signatures, seen_with(&[mine])), None);
}

#[test]
fn the_local_signature_decides_which_documents_admit_another_signature() {
    assert!(admits_another_signature(b"%PDF-1.7\n1 0 obj"));

    for refused in [
        b"PK\x03\x04".as_slice(),
        b"%PDF-1.7\ntrailer <</Encrypt 12 0 R>>",
        b"%PDF-1.7\n/TransformMethod/DocMDP",
    ] {
        assert!(!admits_another_signature(refused));
    }
}
