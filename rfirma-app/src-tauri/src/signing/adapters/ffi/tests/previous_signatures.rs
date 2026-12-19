use super::*;
use crate::signing::domain::document_signatures::{
    DocumentFinding, DocumentSignature, SigningDate, Validity, ValidityReason,
};

#[test]
fn an_unsigned_pdf_reports_no_previous_signatures() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":false,"findings":[]}"#,
    )
    .expect("es valida");

    assert_eq!(report.count(), 0);
    assert!(!report.changed_after_last_signature());
}

#[test]
fn a_previous_signature_translates_the_subject_and_the_issuer_with_the_holder_utilities() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[{
            "subject":"CN=LOVELACE BYRON ADA, SERIALNUMBER=IDCES-00000000T, organizationIdentifier=VATES-A00000000, O=FNMT-RCM",
            "issuer":"CN=AC FNMT Usuarios, OU=Ceres, O=FNMT-RCM, C=ES",
            "serialNumber":"1234567890",
            "signingTime":"2024-01-01T10:00:00Z",
            "validity":"valid","closesDocument":false
        }],"changedAfterLastSignature":false,"findings":[]}"#,
    )
    .expect("es valida");

    assert_eq!(
        report.signatures(),
        [DocumentSignature {
            name: "LOVELACE BYRON ADA".to_owned(),
            id_number: "IDCES-00000000T".to_owned(),
            organization_identifier: Some("VATES-A00000000".to_owned()),
            organization_name: Some("FNMT-RCM".to_owned()),
            issuer: "AC FNMT Usuarios".to_owned(),
            certificate_subject: "CN=LOVELACE BYRON ADA, SERIALNUMBER=IDCES-00000000T, organizationIdentifier=VATES-A00000000, O=FNMT-RCM".to_owned(),
            certificate_issuer: "CN=AC FNMT Usuarios, OU=Ceres, O=FNMT-RCM, C=ES".to_owned(),
            certificate_serial_number: "1234567890".to_owned(),
            certificate_valid_from: None,
            certificate_valid_until: None,
            signature_algorithm: None,
            profile: None,
            signing_time: Some("2024-01-01T10:00:00Z".to_owned()),
            validity: Validity::Valid,
            validity_reason: None,
            signing_date: None,
            closes_document: false,
            countersignatures: Vec::new(),
        }]
    );
}

#[test]
fn a_previous_signature_without_a_signing_time_crosses_as_nothing_and_not_a_failure() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[{
            "subject":"CN=LOVELACE BYRON ADA",
            "issuer":"CN=AC FNMT Usuarios",
            "serialNumber":"1",
            "signingTime":null,
            "validity":"valid","closesDocument":false
        }],"changedAfterLastSignature":false,"findings":[]}"#,
    )
    .expect("es valida");

    assert_eq!(report.signatures()[0].signing_time, None);
}

#[test]
fn a_signature_crosses_with_its_countersignatures() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[{
            "subject":"CN=LOVELACE BYRON ADA",
            "issuer":"CN=AC FNMT Usuarios",
            "serialNumber":"1",
            "signingTime":null,
            "validity":"valid","closesDocument":false,
            "countersignatures":[{
                "subject":"CN=BABBAGE CHARLES",
                "issuer":"CN=AC FNMT Usuarios",
                "serialNumber":"2",
                "signingTime":null,
                "validity":"valid","closesDocument":false,
                "countersignatures":[]
            }]
        }],"changedAfterLastSignature":false,"findings":[]}"#,
    )
    .expect("es valida");

    let signature = &report.signatures()[0];
    assert_eq!(signature.countersignatures.len(), 1);
    assert_eq!(signature.countersignatures[0].name, "BABBAGE CHARLES");
    assert_eq!(report.warning_count(), 0);
}

#[test]
fn a_previous_signatures_answer_missing_the_list_is_a_malformed_answer() {
    assert!(parse_previous_signatures(
        r#"{"ok":true,"changedAfterLastSignature":false,"findings":[]}"#
    )
    .is_err());
}

#[test]
fn a_previous_signatures_answer_missing_the_changed_flag_is_a_malformed_answer() {
    assert!(parse_previous_signatures(r#"{"ok":true,"signatures":[],"findings":[]}"#).is_err());
}

fn a_report_with_one_signature(validity: &str) -> String {
    format!(
        r#"{{"ok":true,"signatures":[{{
            "subject":"CN=LOVELACE BYRON ADA",
            "issuer":"CN=AC FNMT Usuarios",
            "serialNumber":"1",
            "signingTime":null,
            "closesDocument":false,
            {validity}
        }}],"changedAfterLastSignature":false,"findings":[]}}"#
    )
}

#[test]
fn a_previous_signature_carries_its_validity_and_the_worst_reason() {
    let expired = parse_previous_signatures(&a_report_with_one_signature(
        r#""validity":"expired","validityReason":{"kind":"certificateExpired",
            "date":"2020-01-01T00:00:00Z","holder":null,"closedBy":null}"#,
    ))
    .expect("es valida");
    let closed = parse_previous_signatures(&a_report_with_one_signature(
        r#""validity":"invalid","validityReason":{"kind":"cosignNotAdmitted",
            "date":null,"holder":null,"closedBy":"CN=BABBAGE CHARLES"}"#,
    ))
    .expect("es valida");

    assert_eq!(expired.signatures()[0].validity, Validity::Expired);
    assert_eq!(
        expired.signatures()[0].validity_reason,
        Some(ValidityReason::CertificateExpired {
            date: "2020-01-01T00:00:00Z".to_owned(),
            holder: None,
        })
    );
    assert_eq!(closed.signatures()[0].validity, Validity::Invalid);
    assert_eq!(
        closed.signatures()[0].validity_reason,
        Some(ValidityReason::CosignNotAdmitted {
            closed_by: Some("BABBAGE CHARLES".to_owned()),
        })
    );
}

#[test]
fn every_other_reason_crosses_by_its_name() {
    let reasons = [
        ("modifiedAfterSigning", ValidityReason::ModifiedAfterSigning),
        ("damaged", ValidityReason::Damaged),
        ("unknownSignatureType", ValidityReason::UnknownSignatureType),
        ("unsupportedAlgorithm", ValidityReason::UnsupportedAlgorithm),
        (
            "certificateNotYetValid",
            ValidityReason::CertificateNotYetValid {
                date: "2030-01-01T00:00:00Z".to_owned(),
            },
        ),
    ];

    for (kind, expected) in reasons {
        let report = parse_previous_signatures(&a_report_with_one_signature(&format!(
            r#""validity":"invalid","validityReason":{{"kind":"{kind}",
                "date":"2030-01-01T00:00:00Z","holder":null,"closedBy":null}}"#
        )))
        .expect("es valida");
        assert_eq!(report.signatures()[0].validity_reason, Some(expected));
    }
}

#[test]
fn the_findings_of_the_document_cross_apart_from_the_signatures() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":true,
            "findings":["modifiedAfterLastSignature","formFilledAfterSigning","contentAddedOnTop"]}"#,
    )
    .expect("es valida");

    assert_eq!(
        report.findings(),
        [
            DocumentFinding::ModifiedAfterLastSignature,
            DocumentFinding::FormFilledAfterSigning,
            DocumentFinding::ContentAddedOnTop,
        ]
    );
}

#[test]
fn a_previous_signature_without_a_validity_is_a_malformed_answer() {
    assert!(
        parse_previous_signatures(&a_report_with_one_signature(r#""validityReason":null"#))
            .is_err()
    );
}

#[test]
fn a_validity_a_reason_or_a_finding_this_binary_does_not_know_is_a_malformed_answer() {
    assert!(
        parse_previous_signatures(&a_report_with_one_signature(r#""validity":"quiza""#)).is_err()
    );
    assert!(parse_previous_signatures(&a_report_with_one_signature(
        r#""validity":"invalid","validityReason":{"kind":"quiza"}"#
    ))
    .is_err());
    assert!(parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":false,"findings":["quiza"]}"#
    )
    .is_err());
}

#[test]
fn a_previous_signatures_answer_missing_the_findings_is_a_malformed_answer() {
    assert!(parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":false}"#
    )
    .is_err());
}

fn a_valid_signature_with(fields: &str) -> String {
    format!(
        r#"{{"ok":true,"signatures":[{{
            "subject":"CN=LOVELACE BYRON ADA",
            "issuer":"CN=AC FNMT Usuarios",
            "serialNumber":"1",
            "signingTime":null,
            "validity":"valid",
            {fields}
        }}],"changedAfterLastSignature":false,"findings":[]}}"#
    )
}

#[test]
fn the_signing_date_says_whether_it_is_declared_or_stamped_and_by_which_tsa() {
    let declared = parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":false,
            "signingDate":{"kind":"declared","at":"2026-09-26T10:00:00Z","tsa":null}"#,
    ))
    .expect("es valida");
    let stamped = parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":false,
            "signingDate":{"kind":"stamped","at":"2019-01-01T00:00:00Z","tsa":"CN=TSA"}"#,
    ))
    .expect("es valida");

    assert_eq!(
        declared.signatures()[0].signing_date,
        Some(SigningDate::Declared {
            at: "2026-09-26T10:00:00Z".to_owned()
        })
    );
    assert_eq!(
        stamped.signatures()[0].signing_date,
        Some(SigningDate::Stamped {
            at: "2019-01-01T00:00:00Z".to_owned(),
            tsa: "TSA".to_owned(),
        })
    );
}

#[test]
fn the_certification_that_closes_the_document_crosses_marked() {
    let report = parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":true,"signingDate":null"#,
    ))
    .expect("es valida");

    assert!(report.signatures()[0].closes_document);
    assert_eq!(report.signatures()[0].signing_date, None);
}

#[test]
fn a_signature_without_the_closing_mark_or_with_an_unknown_kind_of_date_is_a_malformed_answer() {
    assert!(parse_previous_signatures(&a_valid_signature_with(r#""signingDate":null"#)).is_err());
    assert!(parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":false,"signingDate":{"kind":"quiza","at":"2019-01-01T00:00:00Z"}"#
    ))
    .is_err());
    assert!(parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":false,"signingDate":{"kind":"stamped","at":"2019-01-01T00:00:00Z"}"#
    ))
    .is_err());
}

#[test]
fn a_previous_signature_carries_the_validity_algorithm_and_profile_when_the_bridge_sends_them() {
    let report = parse_previous_signatures(&a_report_with_the_certificate_fields(
        r#""validFrom":"2025-01-01T00:00:00Z","validUntil":"2030-01-01T00:00:00Z","signatureAlgorithm":"SHA256withRSA","profile":"PAdES B-B-Level","#,
    ))
    .expect("es valida");

    let signature = &report.signatures()[0];
    assert_eq!(
        signature.certificate_valid_from.as_deref(),
        Some("2025-01-01T00:00:00Z")
    );
    assert_eq!(
        signature.certificate_valid_until.as_deref(),
        Some("2030-01-01T00:00:00Z")
    );
    assert_eq!(
        signature.signature_algorithm.as_deref(),
        Some("SHA256withRSA")
    );
    assert_eq!(signature.profile.as_deref(), Some("PAdES B-B-Level"));
}

#[test]
fn a_previous_signature_without_those_fields_or_with_them_null_crosses_them_as_nothing() {
    for fields in ["", r#""validFrom":null,"profile":null,"#] {
        let report = parse_previous_signatures(&a_report_with_the_certificate_fields(fields))
            .expect("es valida");

        let signature = &report.signatures()[0];
        assert_eq!(signature.certificate_valid_from, None);
        assert_eq!(signature.certificate_valid_until, None);
        assert_eq!(signature.signature_algorithm, None);
        assert_eq!(signature.profile, None);
    }
}

fn a_report_with_the_certificate_fields(fields: &str) -> String {
    format!(
        r#"{{"ok":true,"signatures":[{{"subject":"CN=A","issuer":"CN=B","serialNumber":"1",{fields}"signingTime":null,"status":null,"reason":null,"validity":"valid","closesDocument":false}}],"changedAfterLastSignature":false,"findings":[]}}"#
    )
}

#[test]
fn the_holder_the_closer_and_the_tsa_cross_by_their_common_name() {
    let distinguished = "CN=BABBAGE CHARLES - 00000000T,2.5.4.4=#0c0742414242414745,SERIALNUMBER=IDCES-00000000T,C=ES";
    let expired = parse_previous_signatures(&a_report_with_one_signature(&format!(
        r#""validity":"expired","validityReason":{{"kind":"certificateExpired",
            "date":"2020-01-01T00:00:00Z","holder":"{distinguished}","closedBy":null}}"#
    )))
    .expect("es valida");
    let closed = parse_previous_signatures(&a_report_with_one_signature(&format!(
        r#""validity":"invalid","validityReason":{{"kind":"cosignNotAdmitted",
            "date":null,"holder":null,"closedBy":"{distinguished}"}}"#
    )))
    .expect("es valida");
    let stamped = parse_previous_signatures(&a_valid_signature_with(
        r#""closesDocument":false,
            "signingDate":{"kind":"stamped","at":"2019-01-01T00:00:00Z","tsa":"CN=Sellos de prueba,O=FNMT-RCM,C=ES"}"#,
    ))
    .expect("es valida");

    assert_eq!(
        expired.signatures()[0].validity_reason,
        Some(ValidityReason::CertificateExpired {
            date: "2020-01-01T00:00:00Z".to_owned(),
            holder: Some("BABBAGE CHARLES - 00000000T".to_owned()),
        })
    );
    assert_eq!(
        closed.signatures()[0].validity_reason,
        Some(ValidityReason::CosignNotAdmitted {
            closed_by: Some("BABBAGE CHARLES - 00000000T".to_owned()),
        })
    );
    assert_eq!(
        stamped.signatures()[0].signing_date,
        Some(SigningDate::Stamped {
            at: "2019-01-01T00:00:00Z".to_owned(),
            tsa: "Sellos de prueba".to_owned(),
        })
    );
}

#[test]
fn a_pdf_report_says_how_many_pages_the_document_has() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":false,"findings":[],"pageCount":7}"#,
    )
    .expect("es valida");

    assert_eq!(report.page_count(), Some(7));
}

#[test]
fn a_report_without_pages_is_of_a_document_the_bridge_could_not_count() {
    let report = parse_previous_signatures(
        r#"{"ok":true,"signatures":[],"changedAfterLastSignature":false,"findings":[]}"#,
    )
    .expect("es valida");

    assert_eq!(report.page_count(), None);
}
