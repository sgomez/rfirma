use super::*;

const C: &str = "/carpeta/c.pdf";

#[test]
fn after_a_ctrl_c_no_more_documents_start_and_the_pending_leave_cancelled_with_130() {
    let files = pdfs(&[A, B, C]);
    let signer = BatchSigner::default();
    let terminal = ReportingTerminal {
        interrupted_after: Some(1),
        ..ReportingTerminal::default()
    };

    let outcome = masssigned_with(
        &[
            "masssign", "-i", A, "-i", B, "-i", C, "-alias", "yo", "--json",
        ],
        &files,
        &signer,
        &terminal,
    );

    assert_eq!(outcome.exit_code, INTERRUPTED, "{}", said(&outcome));
    assert_eq!(*signer.signed.borrow(), vec![PathBuf::from(A)]);
    assert_eq!(files.at("/carpeta/b-firmado.pdf"), None);
    assert_eq!(files.at("/carpeta/c-firmado.pdf"), None);
    assert_eq!(
        the_json_of(&outcome)["documents"],
        json!([
            {"input": A, "output": signed_in_the_folder("a-firmado.pdf")},
            {"input": B, "failure": "cancelled"},
            {"input": C, "failure": "cancelled"},
        ])
    );
}

#[test]
fn a_ctrl_c_before_the_first_document_signs_nothing_and_still_says_what_was_left() {
    let files = pdfs(&[A, B]);
    let signer = BatchSigner::default();
    let terminal = ReportingTerminal {
        interrupted_after: Some(0),
        ..ReportingTerminal::default()
    };

    let outcome = masssigned_with(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "--json"],
        &files,
        &signer,
        &terminal,
    );

    assert_eq!(outcome.exit_code, INTERRUPTED, "{}", said(&outcome));
    assert!(signer.signed.borrow().is_empty());
    assert_eq!(
        the_json_of(&outcome)["documents"],
        json!([
            {"input": A, "failure": "cancelled"},
            {"input": B, "failure": "cancelled"},
        ])
    );
}

#[test]
fn a_lost_session_stops_the_batch_and_the_pending_go_unsigned_with_its_reason() {
    let files = pdfs(&[A, B, C]);
    let signer = BatchSigner {
        session_lost_at: Some(B),
        ..BatchSigner::default()
    };

    let outcome = masssigned(
        &[
            "masssign", "-i", A, "-i", B, "-i", C, "-alias", "yo", "--json",
        ],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert_eq!(*signer.signed.borrow(), vec![PathBuf::from(A)]);
    assert_eq!(files.at("/carpeta/c-firmado.pdf"), None);
    assert_eq!(
        the_json_of(&outcome)["documents"],
        json!([
            {"input": A, "output": signed_in_the_folder("a-firmado.pdf")},
            {"input": B, "failure": "tokenAbsent"},
            {"input": C, "failure": "tokenAbsent"},
        ])
    );
}

#[test]
fn each_document_left_unsigned_by_the_stop_still_reports_its_line() {
    let files = pdfs(&[A, B]);
    let terminal = ReportingTerminal {
        interrupted_after: Some(1),
        ..ReportingTerminal::default()
    };

    masssigned_with(
        &["masssign", "-i", A, "-i", B, "-alias", "yo"],
        &files,
        &BatchSigner::default(),
        &terminal,
    );

    let reported = terminal.reported.borrow();
    assert_eq!(reported.len(), 2, "{reported:?}");
    assert!(
        reported[1].starts_with("[2/2] b.pdf → sin firmar"),
        "{reported:?}"
    );
}
