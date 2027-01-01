use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::documents::domain::mass_signing::{
    signed_one_by_one, DocumentFailure, DocumentOutcome, Inspection, MassDocument, MassEntry,
    MassSigning, WriteRefusal, CANCELLED,
};
use crate::identity::application::tests::a_usable_certificate;
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::CertificateRef;
use crate::identity::domain::error::TokenError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::signing::application::tests::{
    ABridgeThatSigns, AnEngineThatReports, AnIsolateWith, DocumentsInMemory,
};
use crate::signing::domain::{
    DocumentFinding, DocumentSignature, DocumentSignatures, Language, PadesRect, PageSet,
    SigningChoice, Validity,
};

const A_PDF: &[u8] = b"%PDF-1.7 contenido";
const FIRST: &str = "/home/quien/Contratos/a.pdf";
const SECOND: &str = "/home/quien/Contratos/b.pdf";

struct ATokenThatSigns;

impl crate::signing::ports::Signer for ATokenThatSigns {
    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::NotNeeded)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        Ok(data.to_vec())
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &ProtectedSecret,
    ) -> Result<(), TokenError> {
        Ok(())
    }
}

fn a_choice() -> SigningChoice {
    SigningChoice {
        placement: None,
        content: None,
        signed_at: "19/12/2026 10:00".to_owned(),
        rubric: None,
        language: Language::Spanish,
        allow_unregistered_signatures: false,
        always_create_revision: false,
    }
}

const A_RECT: PadesRect = PadesRect {
    lower_left_x: 10,
    lower_left_y: 10,
    upper_right_x: 110,
    upper_right_y: 60,
};

fn the_last_page() -> BatchChoice {
    BatchChoice {
        choice: a_choice(),
        template: Some((A_RECT, PageSet::written("-1").expect("se lee"))),
    }
}

fn an_entry(input: &str, page_count: Option<u32>) -> MassEntry {
    MassEntry {
        id: input.to_owned(),
        input: PathBuf::from(input),
        inside: None,
        inspection: Inspection::Admitted {
            previous_signatures: false,
            page_count,
        },
        included: true,
    }
}

struct Run {
    written: Vec<PathBuf>,
    told: Vec<(usize, usize, bool)>,
    report: crate::documents::domain::mass_signing::MassSigningReport,
}

fn run(
    entries: &[MassEntry],
    batch: &BatchChoice,
    bridge: &ABridgeThatSigns,
    stop_after_the_first: bool,
) -> Run {
    let stop = &AtomicBool::new(false);
    let files = DocumentsInMemory::default()
        .with(FIRST, A_PDF)
        .with(SECOND, A_PDF);
    let certificate = a_usable_certificate("FIRMA");
    let written = RefCell::new(Vec::new());
    let told = RefCell::new(Vec::new());
    let signing = MassSigning::of(
        entries
            .iter()
            .map(|entry| MassDocument::beside_its_original(&entry.input))
            .collect(),
        0,
    );
    let report = {
        let mut write_new = |path: &Path, _bytes: &[u8]| -> Result<(), WriteRefusal> {
            written.borrow_mut().push(path.to_path_buf());
            Ok(())
        };
        let mut progress = |position: usize, total: usize, outcome: &DocumentOutcome| {
            told.borrow_mut()
                .push((position, total, outcome.result.is_ok()));
            if stop_after_the_first {
                stop.store(true, Ordering::SeqCst);
            }
        };
        let told_as =
            |failure: crate::signing::application::session::CycleFailure| DocumentFailure {
                situation: "unknown".to_owned(),
                detail: format!("{failure:?}"),
            };
        let mut steps = DesktopBatch {
            files: &files,
            signer: &ATokenThatSigns,
            isolate: &AnIsolateWith(bridge),
            certificate: &certificate,
            batch,
            secret: &ProtectedSecret::new(b""),
            entries,
            write_new: &mut write_new,
            progress: &mut progress,
            stop,
            told_as: &told_as,
        };
        signed_one_by_one(&signing, &mut steps).expect("la sesión se abre")
    };
    Run {
        written: written.into_inner(),
        told: told.into_inner(),
        report,
    }
}

#[test]
fn each_document_is_signed_in_the_order_of_the_list_and_told_as_soon_as_it_is_out() {
    let bridge = ABridgeThatSigns::default();
    let entries = [an_entry(FIRST, Some(2)), an_entry(SECOND, Some(5))];

    let run = run(&entries, &the_last_page(), &bridge, false);

    assert_eq!(
        run.written,
        [
            PathBuf::from("/home/quien/Contratos/a-firmado.pdf"),
            PathBuf::from("/home/quien/Contratos/b-firmado.pdf")
        ]
    );
    assert_eq!(run.told[0], (1, 2, true));
    assert_eq!(run.report.signed(), 2);
}

#[test]
fn the_box_lands_on_the_page_resolved_in_each_document() {
    let bridge = ABridgeThatSigns::default();
    let entries = [an_entry(FIRST, Some(2)), an_entry(SECOND, Some(5))];

    run(&entries, &the_last_page(), &bridge, false);

    let calls = bridge.calls();
    assert!(calls[0].extra_params.contains("signaturePages=2"));
    assert!(calls[1].extra_params.contains("signaturePages=5"));
}

#[test]
fn a_document_whose_pages_do_not_resolve_is_signed_without_the_visible_signature_and_warned() {
    let bridge = ABridgeThatSigns::default();
    let batch = BatchChoice {
        choice: a_choice(),
        template: Some((A_RECT, PageSet::written("2-5").expect("se lee"))),
    };
    let entries = [an_entry(FIRST, Some(3))];

    let run = run(&entries, &batch, &bridge, false);

    assert!(!bridge.calls()[0].extra_params.contains("signaturePages"));
    assert_eq!(run.report.outcomes[0].warnings, [PAGE_NOT_FOUND]);
    assert!(run.report.outcomes[0].result.is_ok());
}

#[test]
fn a_stop_lets_the_document_in_progress_finish_and_leaves_the_rest_cancelled() {
    let bridge = ABridgeThatSigns::default();
    let entries = [an_entry(FIRST, Some(1)), an_entry(SECOND, Some(1))];

    let run = run(&entries, &the_last_page(), &bridge, true);

    assert_eq!(run.written.len(), 1);
    assert!(run.report.stopped);
    assert_eq!(
        run.report.outcomes[1]
            .result
            .as_ref()
            .expect_err("no se firmó")
            .situation,
        CANCELLED
    );
}

#[test]
fn what_was_refused_before_the_pin_is_not_signed_and_the_batch_goes_on() {
    let bridge = ABridgeThatSigns::default();
    let refused = MassEntry {
        inspection: Inspection::Rejected(DocumentFailure {
            situation: "documentEncrypted".to_owned(),
            detail: "con contraseña".to_owned(),
        }),
        ..an_entry(FIRST, None)
    };
    let entries = [refused, an_entry(SECOND, Some(1))];

    let run = run(&entries, &the_last_page(), &bridge, false);

    assert_eq!(
        run.report.outcomes[0]
            .result
            .as_ref()
            .expect_err("no se firmó")
            .situation,
        "documentEncrypted"
    );
    assert_eq!(
        run.written,
        [PathBuf::from("/home/quien/Contratos/b-firmado.pdf")]
    );
    assert_eq!(bridge.calls().len(), 1);
}

fn a_previous_signature() -> DocumentSignature {
    DocumentSignature {
        name: "ADA".to_owned(),
        id_number: "99999999R".to_owned(),
        organization_identifier: None,
        organization_name: None,
        issuer: "AC".to_owned(),
        certificate_subject: "CN=ADA".to_owned(),
        certificate_issuer: "CN=AC".to_owned(),
        certificate_serial_number: "01".to_owned(),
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

#[test]
fn the_inspection_keeps_the_page_count_and_whether_it_already_has_signatures() {
    let engine = AnEngineThatReports::default()
        .answering(DocumentSignatures::new(vec![a_previous_signature()], false).with_page_count(7));

    assert_eq!(
        inspected(A_PDF, &engine),
        Inspection::Admitted {
            previous_signatures: true,
            page_count: Some(7)
        }
    );
}

fn the_situation_of(inspection: Inspection) -> Option<String> {
    match inspection {
        Inspection::Rejected(failure) => Some(failure.situation),
        Inspection::Admitted { .. } => None,
    }
}

#[test]
fn a_previous_signature_that_is_not_valid_leaves_the_document_out() {
    for validity in [Validity::Expired, Validity::Invalid] {
        let problematic = DocumentSignature {
            validity,
            ..a_previous_signature()
        };
        let engine = AnEngineThatReports::default().answering(DocumentSignatures::new(
            vec![a_previous_signature(), problematic],
            false,
        ));

        assert_eq!(
            the_situation_of(inspected(A_PDF, &engine)).as_deref(),
            Some("previousSignaturesWithProblems"),
            "{validity:?}"
        );
    }
}

#[test]
fn any_finding_leaves_the_document_out_even_if_every_signature_is_valid() {
    for finding in [
        DocumentFinding::ModifiedAfterLastSignature,
        DocumentFinding::FormFilledAfterSigning,
        DocumentFinding::ContentAddedOnTop,
    ] {
        let engine = AnEngineThatReports::default().answering(
            DocumentSignatures::new(vec![a_previous_signature()], false)
                .with_findings(vec![finding]),
        );

        assert_eq!(
            the_situation_of(inspected(A_PDF, &engine)).as_deref(),
            Some("previousSignaturesWithProblems"),
            "{finding:?}"
        );
    }
}

#[test]
fn a_certified_pdf_still_says_it_is_certified_whatever_its_signatures() {
    let engine = AnEngineThatReports::default().answering(
        DocumentSignatures::new(vec![a_previous_signature()], false)
            .with_findings(vec![DocumentFinding::ContentAddedOnTop]),
    );

    assert_eq!(
        the_situation_of(inspected(b"%PDF-1.7 /DocMDP", &engine)).as_deref(),
        Some("documentCertified")
    );
}

#[test]
fn an_encrypted_pdf_is_refused_with_its_situation_before_the_pin() {
    let engine = AnEngineThatReports::default();

    let inspection = inspected(b"%PDF-1.7\ntrailer\n<< /Encrypt 5 0 R >>\n%%EOF", &engine);

    assert!(matches!(
        inspection,
        Inspection::Rejected(DocumentFailure { situation, .. }) if situation == "documentEncrypted"
    ));
    assert!(!engine.was_asked());
}

#[test]
fn the_pages_of_the_template_are_checked_against_each_document_of_the_review() {
    let last_three = PageSet::written("-3--1").expect("se lee");

    assert!(!pages_unresolved(
        Some(&last_three),
        &an_entry(FIRST, Some(3)).inspection
    ));
    assert!(pages_unresolved(
        Some(&last_three),
        &an_entry(FIRST, Some(2)).inspection
    ));
    assert!(!pages_unresolved(
        None,
        &an_entry(FIRST, Some(2)).inspection
    ));
}
