use super::*;
use crate::signing::domain::DocumentFinding;

const SIGNED_BEFORE: &[u8] = b"%PDF-1.4 con firmas";

#[test]
fn valid_previous_signatures_do_not_stop_anything_and_are_warned_once_for_the_whole_batch() {
    let files = pdfs(&[B]);
    with_the_content(&files, A, SIGNED_BEFORE);
    with_the_content(&files, "/carpeta/c.pdf", SIGNED_BEFORE);
    let reader = Reading {
        reports: vec![("con firmas", signed_by(a_prior_signature()))],
        ..Reading::of_pages(3)
    };

    let terminal = ReportingTerminal::default();

    let outcome = masssigned_reading(
        &[
            "masssign",
            "-i",
            A,
            "-i",
            B,
            "-i",
            "/carpeta/c.pdf",
            "-alias",
            "yo",
        ],
        &files,
        &BatchSigner::default(),
        &terminal,
        &reader,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    let warnings = terminal
        .reported
        .borrow()
        .iter()
        .filter(|line| line.contains("firmas previas"))
        .count();
    assert_eq!(warnings, 1);
}

const EXPIRED_BEFORE: &[u8] = b"%PDF-1.4 con una firma caducada";
const ALTERED_AFTER: &[u8] = b"%PDF-1.4 alterado tras firmarse";

fn signed_by(signature: DocumentSignature) -> DocumentSignatures {
    DocumentSignatures::new(vec![signature], false)
}

fn reading_problems() -> Reading {
    let expired = DocumentSignature {
        validity: Validity::Expired,
        ..a_prior_signature()
    };
    Reading {
        reports: vec![
            ("con firmas", signed_by(a_prior_signature())),
            ("firma caducada", signed_by(expired)),
            (
                "alterado",
                signed_by(a_prior_signature())
                    .with_findings(vec![DocumentFinding::ContentAddedOnTop]),
            ),
        ],
        ..Reading::of_pages(3)
    }
}

#[test]
fn previous_signatures_with_problems_are_a_failure_with_their_reason_and_the_rest_is_signed() {
    let files = FilesInMemory::default();
    with_the_content(&files, A, EXPIRED_BEFORE);
    with_the_content(&files, B, SIGNED_BEFORE);
    with_the_content(&files, "/carpeta/c.pdf", ALTERED_AFTER);
    let signer = BatchSigner::default();
    let terminal = ReportingTerminal::default();

    let outcome = masssigned_reading(
        &[
            "masssign",
            "-i",
            A,
            "-i",
            B,
            "-i",
            "/carpeta/c.pdf",
            "-alias",
            "yo",
            "--json",
        ],
        &files,
        &signer,
        &terminal,
        &reading_problems(),
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert_eq!(*signer.signed.borrow(), vec![PathBuf::from(B)]);
    assert_eq!(
        the_json_of(&outcome)["documents"],
        json!([
            {"input": A, "failure": "previousSignaturesWithProblems"},
            {"input": B, "output": signed_in_the_folder("b-firmado.pdf")},
            {"input": "/carpeta/c.pdf", "failure": "previousSignaturesWithProblems"},
        ])
    );
    let reported = terminal.reported.borrow();
    assert!(
        reported[0].contains("1 documento ya trae firmas previas"),
        "{reported:?}"
    );
    assert!(
        reported[1].starts_with("[1/3] a.pdf → sin firmar: ") && reported[1].contains("problemas"),
        "{reported:?}"
    );
}

#[test]
fn no_config_key_lifts_the_refusal_of_previous_signatures_with_problems() {
    for config in [
        None,
        Some("ownerPassword=x\\nuserPassword=x"),
        Some("allowSigningCertifiedPdfs=true"),
        Some("allowCosigningUnregisteredSignatures=true"),
    ] {
        let files = FilesInMemory::with(A, EXPIRED_BEFORE);
        let signer = BatchSigner::default();
        let mut words = vec!["masssign", "-i", A, "-alias", "yo", "--json"];
        words.extend(config.iter().flat_map(|config| ["-config", *config]));

        let outcome = masssigned_reading(
            &words,
            &files,
            &signer,
            &ReportingTerminal::default(),
            &reading_problems(),
        );

        assert_eq!(outcome.exit_code, FAILED, "{config:?}: {}", said(&outcome));
        assert!(outcome.stdout.is_empty(), "{config:?}");
        assert!(signer.signed.borrow().is_empty(), "{config:?}");
        assert!(
            said(&outcome).contains("firmas previas con problemas"),
            "{config:?}: {}",
            said(&outcome)
        );
    }
}

#[test]
fn no_previous_signature_no_warning() {
    let terminal = ReportingTerminal::default();

    masssigned_with(
        &["masssign", "-i", A, "-alias", "yo"],
        &pdfs(&[A]),
        &BatchSigner::default(),
        &terminal,
    );

    assert!(!terminal
        .reported
        .borrow()
        .join("\n")
        .contains("firmas previas"));
}
