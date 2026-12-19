use super::*;

#[test]
fn sign_hands_the_signer_the_properties_of_config() {
    let files = FilesInMemory::with("doc.pdf", A_PDF);
    let signer = RecordingSigner::default();

    let outcome = signed_over(
        &[
            "sign",
            "-i",
            "doc.pdf",
            "-o",
            "f.pdf",
            "-alias",
            "yo",
            "-config",
            "# motivo\\nsignReason=Conforme\\nheadless=true",
        ],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    let expected = BTreeMap::from([("signReason".to_owned(), "Conforme".to_owned())]);
    assert_eq!(*signer.parameters.borrow(), vec![expected]);
}

#[test]
fn a_config_a_site_could_not_declare_fails_before_opening_any_store() {
    let stores = StoresWith::labels(&["yo"]);
    let signer = RecordingSigner::default();
    let files = FilesInMemory::with("doc.pdf", A_PDF);

    let outcome = attended_in(
        &[
            "sign",
            "-i",
            "doc.pdf",
            "-o",
            "f.pdf",
            "-alias",
            "yo",
            "-config",
            "visibleSignature=want",
        ],
        &stores,
        &RecordingDesktop::default(),
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, FAILED);
    assert!(said(&outcome).contains("-config"), "{}", said(&outcome));
    assert!(!stores.opened.get());
    assert!(signer.asked.borrow().is_empty());
    assert_eq!(files.at("f.pdf"), None);
}

struct PagesOf(u32);

impl SignatureReading for PagesOf {
    fn signatures_in(&self, _document: &[u8]) -> Result<DocumentSignatures, String> {
        Ok(DocumentSignatures::default().with_page_count(self.0))
    }
}

const A_BOX: &str = "signaturePositionOnPageLowerLeftX=10\\nsignaturePositionOnPageLowerLeftY=10\\n\
                     signaturePositionOnPageUpperRightX=100\\nsignaturePositionOnPageUpperRightY=60";

fn signed_on_a_document_of(
    page_count: u32,
    config: &str,
    stores: &StoresWith,
    signer: &RecordingSigner,
) -> (Outcome, FilesInMemory) {
    let files = FilesInMemory::with("doc.pdf", A_PDF);
    let words = arguments_of(&[
        "sign", "-i", "doc.pdf", "-o", "f.pdf", "-alias", "yo", "-config", config,
    ]);
    let ports = CommandLinePorts {
        stores,
        terminal: &ScriptedTerminal,
        descriptor: &ScriptedDescriptor,
        desktop: &RecordingDesktop::default(),
        filter: &Untouched,
        files: &files,
        verifier: &Untouched,
        reader: &PagesOf(page_count),
        time_zone: &Untouched,
        language: crate::signing::domain::Language::Spanish,
        platform: Platform::Linux,
        signer,
        window: &Untouched,
        sha1_allowed: false,
    };
    (attend(&words, &ports), files)
}

#[test]
fn sign_hands_the_bridge_the_pages_of_config_counted_from_the_end() {
    let signer = RecordingSigner::default();

    let (outcome, _) = signed_on_a_document_of(
        7,
        &format!("signaturePages=1-3,-3--1\\n{A_BOX}"),
        &StoresWith::labels(&["yo"]),
        &signer,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    let parameters = &signer.parameters.borrow()[0];
    assert_eq!(
        parameters.get("signaturePages").map(String::as_str),
        Some("1,2,3,5,6,7")
    );
}

#[test]
fn sign_reads_the_single_page_key_of_config_the_same_way() {
    let signer = RecordingSigner::default();

    let (outcome, _) = signed_on_a_document_of(
        4,
        &format!("signaturePage=-1\\n{A_BOX}"),
        &StoresWith::labels(&["yo"]),
        &signer,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    let parameters = &signer.parameters.borrow()[0];
    assert_eq!(
        parameters.get("signaturePages").map(String::as_str),
        Some("4")
    );
    assert_eq!(parameters.get("signaturePage"), None);
}

#[test]
fn a_page_of_config_the_document_does_not_have_fails_before_opening_any_store() {
    for (page_count, pages) in [(2, "-3--1"), (3, "2-5")] {
        let stores = StoresWith::labels(&["yo"]);
        let signer = RecordingSigner::default();

        let (outcome, files) = signed_on_a_document_of(
            page_count,
            &format!("signaturePages={pages}\\n{A_BOX}"),
            &stores,
            &signer,
        );

        assert_eq!(outcome.exit_code, FAILED, "«{pages}» en {page_count}");
        assert!(said(&outcome).contains(pages), "{}", said(&outcome));
        assert!(!stores.opened.get());
        assert!(signer.asked.borrow().is_empty());
        assert_eq!(files.at("f.pdf"), None);
    }
}

#[test]
fn pages_of_config_that_are_not_the_page_syntax_fail() {
    let stores = StoresWith::labels(&["yo"]);
    let signer = RecordingSigner::default();

    let (outcome, _) = signed_on_a_document_of(
        3,
        &format!("signaturePages=--1\\n{A_BOX}"),
        &stores,
        &signer,
    );

    assert_eq!(outcome.exit_code, FAILED);
    assert!(said(&outcome).contains("--1"), "{}", said(&outcome));
    assert!(signer.asked.borrow().is_empty());
}
