use serde_json::{json, Value};

use super::schema::conforming_json;
use super::*;
use crate::desktop::ports::BatchSigningFailure;
use crate::signing::domain::{DocumentSignature, Validity};

const A: &str = "/carpeta/a.pdf";
const B: &str = "/carpeta/b.pdf";

fn signed_in_the_folder(name: &str) -> String {
    Path::new("/carpeta").join(name).display().to_string()
}

#[derive(Default)]
struct BatchSigner {
    signed: RefCell<Vec<PathBuf>>,
    parameters: RefCell<Vec<BTreeMap<String, String>>>,
    failing: Vec<&'static str>,
    unopened: bool,
    session_lost_at: Option<&'static str>,
    remembered: RefCell<Vec<String>>,
}

impl DocumentSigner for BatchSigner {
    fn sign(&self, request: &CommandLineSigning<'_>) -> Result<Vec<u8>, String> {
        panic!("masssign no firma de uno en uno: {:?}", request.input)
    }

    fn sign_in_a_batch(
        &self,
        request: &CommandLineSigning<'_>,
        _secret: &mut Option<ProtectedSecret>,
    ) -> Result<Vec<u8>, BatchSigningFailure> {
        if self.unopened {
            return Err(BatchSigningFailure::Unopened(
                "el PIN no es correcto".to_owned(),
            ));
        }
        if self
            .session_lost_at
            .is_some_and(|path| Path::new(path) == request.input)
        {
            return Err(BatchSigningFailure::Document {
                situation: "tokenAbsent".to_owned(),
                detail: "CKR_DEVICE_REMOVED".to_owned(),
            });
        }
        if self
            .failing
            .iter()
            .any(|path| Path::new(path) == request.input)
        {
            return Err(BatchSigningFailure::Document {
                situation: "pdfDamaged".to_owned(),
                detail: "el PDF está dañado".to_owned(),
            });
        }
        self.signed.borrow_mut().push(request.input.to_path_buf());
        self.parameters
            .borrow_mut()
            .push(request.parameters.clone());
        Ok(SIGNED.to_vec())
    }

    fn remember(&self, certificate: &TokenCertificate) {
        self.remembered
            .borrow_mut()
            .push(certificate.reference().label().to_owned());
    }

    fn remembered(&self) -> Option<CertificateRef> {
        None
    }
}

#[derive(Default)]
struct ReportingTerminal {
    reported: RefCell<Vec<String>>,
    interrupted_after: Option<usize>,
    watching: Cell<bool>,
}

impl Terminal for ReportingTerminal {
    fn is_interactive(&self) -> bool {
        false
    }

    fn secret(&self, asked: &AskedSecret<'_>) -> Result<ProtectedSecret, String> {
        panic!("el secreto de {} lo pide el firmante", asked.alias)
    }

    fn chosen(&self, offered: &[OfferedCertificate], _preselected: usize) -> Result<usize, String> {
        panic!(
            "estas pruebas no eligen entre {} certificados",
            offered.len()
        )
    }

    fn report(&self, line: &str) {
        self.reported.borrow_mut().push(line.to_owned());
    }

    fn watch_for_interruptions(&self) {
        self.watching.set(true);
    }

    fn interrupted(&self) -> bool {
        self.watching.get()
            && self
                .interrupted_after
                .is_some_and(|lines| self.reported.borrow().len() >= lines)
    }
}

fn pdfs(paths: &[&str]) -> FilesInMemory {
    let files = FilesInMemory::default();
    for path in paths {
        files
            .files
            .borrow_mut()
            .insert(PathBuf::from(path), A_PDF.to_vec());
    }
    files
}

struct Reading {
    page_count: u32,
    signed: Vec<&'static str>,
    cannot_read: Vec<&'static str>,
}

impl Reading {
    fn of_pages(page_count: u32) -> Self {
        Self {
            page_count,
            signed: Vec::new(),
            cannot_read: Vec::new(),
        }
    }
}

impl SignatureReading for Reading {
    fn signatures_in(&self, document: &[u8]) -> Result<DocumentSignatures, String> {
        let text = String::from_utf8_lossy(document);
        if self.cannot_read.iter().any(|marker| text.contains(marker)) {
            return Err("no se puede abrir".to_owned());
        }
        let signatures = if self.signed.iter().any(|marker| text.contains(marker)) {
            vec![a_prior_signature()]
        } else {
            Vec::new()
        };
        Ok(DocumentSignatures::new(signatures, false).with_page_count(self.page_count))
    }
}

fn a_prior_signature() -> DocumentSignature {
    DocumentSignature {
        name: "UNA PERSONA".to_owned(),
        id_number: String::new(),
        organization_identifier: None,
        organization_name: None,
        issuer: "AC".to_owned(),
        certificate_subject: "CN=UNA PERSONA".to_owned(),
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

fn masssigned_with(
    words: &[&str],
    files: &FilesInMemory,
    signer: &BatchSigner,
    terminal: &ReportingTerminal,
) -> Outcome {
    masssigned_reading(words, files, signer, terminal, &Reading::of_pages(3))
}

fn masssigned_reading(
    words: &[&str],
    files: &FilesInMemory,
    signer: &BatchSigner,
    terminal: &ReportingTerminal,
    reader: &Reading,
) -> Outcome {
    let stores = StoresWith::labels(&["yo"]);
    let ports = CommandLinePorts {
        stores: &stores,
        terminal,
        descriptor: &ScriptedDescriptor,
        desktop: &RecordingDesktop::default(),
        filter: &Untouched,
        files,
        verifier: &Untouched,
        reader,
        time_zone: &Untouched,
        language: crate::signing::domain::Language::Spanish,
        platform: Platform::Linux,
        signer,
        window: &Untouched,
        sha1_allowed: false,
    };
    attend(&arguments_of(words), &ports)
}

fn masssigned(words: &[&str], files: &FilesInMemory, signer: &BatchSigner) -> Outcome {
    masssigned_with(words, files, signer, &ReportingTerminal::default())
}

fn the_json_of(outcome: &Outcome) -> Value {
    conforming_json("masssign", &outcome.stdout)
}

#[test]
fn masssign_signs_each_pdf_beside_its_original_with_the_signed_name() {
    let files = pdfs(&[A, B]);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", B, "-alias", "yo"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert_eq!(files.at("/carpeta/a-firmado.pdf").as_deref(), Some(SIGNED));
    assert_eq!(files.at("/carpeta/b-firmado.pdf").as_deref(), Some(SIGNED));
    assert_eq!(files.at(A).as_deref(), Some(A_PDF));
    assert_eq!(
        *signer.signed.borrow(),
        vec![PathBuf::from(A), PathBuf::from(B)]
    );
    assert!(outcome.stdout.is_empty());
    assert_eq!(*signer.remembered.borrow(), vec!["yo".to_owned()]);
}

#[test]
fn masssign_never_overwrites_and_numbers_the_namesake() {
    let files = pdfs(&[A]);
    files.files.borrow_mut().insert(
        PathBuf::from("/carpeta/a-firmado.pdf"),
        b"de antes".to_vec(),
    );

    let outcome = masssigned(
        &["masssign", "-i", A, "-alias", "yo"],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert_eq!(
        files.at("/carpeta/a-firmado.pdf").as_deref(),
        Some(&b"de antes"[..])
    );
    assert_eq!(
        files.at("/carpeta/a-firmado-2.pdf").as_deref(),
        Some(SIGNED)
    );
}

#[test]
fn a_document_that_fails_does_not_stop_the_batch_and_the_json_says_why() {
    let files = pdfs(&[A, B]);
    let signer = BatchSigner {
        failing: vec![A],
        ..BatchSigner::default()
    };

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "--json"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert_eq!(files.at("/carpeta/a-firmado.pdf"), None);
    assert_eq!(files.at("/carpeta/b-firmado.pdf").as_deref(), Some(SIGNED));
    let result = the_json_of(&outcome);
    assert_eq!(result["format"], "PAdES");
    assert_eq!(result["certificate"], json!({"alias": "yo"}));
    assert_eq!(result["skipped"], 0);
    assert_eq!(
        result["documents"],
        json!([
            {"input": A, "failure": "pdfDamaged"},
            {"input": B, "output": signed_in_the_folder("b-firmado.pdf")},
        ])
    );
}

#[test]
fn a_write_that_fails_counts_as_a_failure_of_that_document_and_leaves_nothing() {
    let files = FilesInMemory {
        unwritable: vec![PathBuf::from("/carpeta/a-firmado.pdf")],
        ..pdfs(&[A, B])
    };

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "-json"],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert_eq!(files.at("/carpeta/a-firmado.pdf"), None);
    assert_eq!(files.at("/carpeta/b-firmado.pdf").as_deref(), Some(SIGNED));
    assert_eq!(
        the_json_of(&outcome)["documents"][0],
        json!({"input": A, "failure": "folderUnwritable"})
    );
}

#[test]
fn a_secret_that_opens_nothing_signs_nothing_and_fails_without_json() {
    let files = pdfs(&[A, B]);
    let signer = BatchSigner {
        unopened: true,
        ..BatchSigner::default()
    };

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "-json"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, FAILED, "{}", said(&outcome));
    assert!(outcome.stdout.is_empty());
    assert!(
        said(&outcome).contains("el PIN no es correcto"),
        "{}",
        said(&outcome)
    );
    assert_eq!(files.at("/carpeta/a-firmado.pdf"), None);
    assert!(signer.remembered.borrow().is_empty());
}

#[test]
fn what_is_not_a_pdf_is_skipped_and_only_counted() {
    let files = pdfs(&[A]);
    files
        .files
        .borrow_mut()
        .insert(PathBuf::from("/carpeta/notas.xml"), AN_XML.to_vec());

    let outcome = masssigned(
        &[
            "masssign",
            "-i",
            "/carpeta/notas.xml",
            "-i",
            A,
            "-alias",
            "yo",
            "-json",
        ],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    let result = the_json_of(&outcome);
    assert_eq!(result["skipped"], 1);
    assert_eq!(
        result["documents"],
        json!([{"input": A, "output": signed_in_the_folder("a-firmado.pdf")}])
    );
    assert!(said(&outcome).contains("1 fichero"), "{}", said(&outcome));
    assert_eq!(files.at("/carpeta/notas-firmado.xml"), None);
}

#[test]
fn with_no_pdf_at_all_nothing_is_signed_and_it_fails_without_json() {
    let files = FilesInMemory::with("/carpeta/notas.xml", AN_XML);

    let outcome = masssigned(
        &[
            "masssign",
            "-i",
            "/carpeta/notas.xml",
            "-alias",
            "yo",
            "-json",
        ],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, FAILED, "{}", said(&outcome));
    assert!(outcome.stdout.is_empty());
    assert!(said(&outcome).contains("ningún PDF"), "{}", said(&outcome));
}

#[test]
fn each_document_reports_its_line_with_a_counter_as_it_finishes() {
    let files = pdfs(&[A, B]);
    let terminal = ReportingTerminal::default();
    let signer = BatchSigner {
        failing: vec![B],
        ..BatchSigner::default()
    };

    masssigned_with(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "-json"],
        &files,
        &signer,
        &terminal,
    );

    let reported = terminal.reported.borrow();
    assert_eq!(reported.len(), 2, "{reported:?}");
    assert_eq!(
        reported[0],
        format!("[1/2] a.pdf → {}", signed_in_the_folder("a-firmado.pdf"))
    );
    assert!(
        reported[1].starts_with("[2/2] b.pdf → sin firmar"),
        "{reported:?}"
    );
    assert!(reported[1].contains("el PDF está dañado"), "{reported:?}");
}

#[test]
fn masssign_refuses_what_only_makes_sense_for_one_document() {
    for words in [
        &["masssign", "-i", A, "-alias", "yo", "-gui"][..],
        &["masssign", "-i", A, "-alias", "yo", "-xml"][..],
        &["masssign", "-i", A, "-alias", "yo", "-format", "cades"][..],
        &["masssign", "-i", A, "-alias", "yo", "-format", "xades"][..],
        &["masssign", "-alias", "yo"][..],
        &["masssign", "-i", A][..],
    ] {
        let files = pdfs(&[A]);

        let outcome = masssigned(words, &files, &BatchSigner::default());

        assert_eq!(outcome.exit_code, REFUSED, "{words:?}: {}", said(&outcome));
        assert!(outcome.stdout.is_empty(), "{words:?}");
        assert_eq!(files.at("/carpeta/a-firmado.pdf"), None, "{words:?}");
    }
}

#[test]
fn masssign_accepts_auto_and_pades_as_its_format() {
    for format in ["auto", "pades", "PAdES"] {
        let files = pdfs(&[A]);

        let outcome = masssigned(
            &["masssign", "-i", A, "-alias", "yo", "--format", format],
            &files,
            &BatchSigner::default(),
        );

        assert_eq!(outcome.exit_code, SUCCEEDED, "{format}: {}", said(&outcome));
    }
}

#[test]
fn masssign_gives_its_syntax_with_help() {
    let outcome = attended(&["masssign", "--help"]);

    assert_eq!(outcome.exit_code, SUCCEEDED);
    let syntax = String::from_utf8(outcome.stdout).expect("UTF-8");
    assert!(syntax.contains("rfirma masssign -i"), "{syntax}");
}

const ENCRYPTED: &[u8] = b"%PDF-1.4 /Encrypt << /Filter /Standard >>";
const SIGNED_BEFORE: &[u8] = b"%PDF-1.4 con firmas";
const A_BOX: &str = "signaturePositionOnPageLowerLeftX=10\\nsignaturePositionOnPageLowerLeftY=10\\n\
                     signaturePositionOnPageUpperRightX=100\\nsignaturePositionOnPageUpperRightY=60";

fn with_the_content(files: &FilesInMemory, path: &str, bytes: &[u8]) {
    files
        .files
        .borrow_mut()
        .insert(PathBuf::from(path), bytes.to_vec());
}

#[test]
fn what_cannot_be_signed_is_a_failure_with_its_reason_and_the_batch_goes_on() {
    let files = pdfs(&[B]);
    with_the_content(&files, A, ENCRYPTED);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", B, "-alias", "yo", "--json"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert_eq!(*signer.signed.borrow(), vec![PathBuf::from(B)]);
    assert_eq!(
        the_json_of(&outcome)["documents"],
        json!([
            {"input": A, "failure": "documentEncrypted"},
            {"input": B, "output": signed_in_the_folder("b-firmado.pdf")},
        ])
    );
}

#[test]
fn with_nothing_admissible_nothing_is_signed_and_it_fails_without_json() {
    let files = FilesInMemory::default();
    with_the_content(&files, A, ENCRYPTED);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &["masssign", "-i", A, "-alias", "yo", "--json"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, FAILED, "{}", said(&outcome));
    assert!(outcome.stdout.is_empty());
    assert!(signer.signed.borrow().is_empty());
}

#[test]
fn previous_signatures_do_not_stop_anything_and_are_warned_once_for_the_whole_batch() {
    let files = pdfs(&[B]);
    with_the_content(&files, A, SIGNED_BEFORE);
    with_the_content(&files, "/carpeta/c.pdf", SIGNED_BEFORE);
    let reader = Reading {
        signed: vec!["con firmas"],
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

fn signed_with_the_pages(
    pages: &str,
    page_count: u32,
    paths: &[&str],
) -> (Outcome, BatchSigner, ReportingTerminal) {
    let signer = BatchSigner::default();
    let config = format!("signaturePages={pages}\\n{A_BOX}");
    let mut words = vec!["masssign", "-alias", "yo", "--json", "-config", &config];
    for path in paths {
        words.extend(["-i", path]);
    }
    let terminal = ReportingTerminal::default();
    let outcome = masssigned_reading(
        &words,
        &pdfs(paths),
        &signer,
        &terminal,
        &Reading::of_pages(page_count),
    );
    (outcome, signer, terminal)
}

#[test]
fn the_visible_signature_goes_to_every_document_with_its_pages_resolved_in_each() {
    let (outcome, signer, _) = signed_with_the_pages("-1", 7, &[A, B]);

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    for parameters in signer.parameters.borrow().iter() {
        assert_eq!(
            parameters.get("signaturePages").map(String::as_str),
            Some("7")
        );
        assert!(parameters.contains_key("signaturePositionOnPageLowerLeftX"));
    }
    assert_eq!(signer.parameters.borrow().len(), 2);
}

#[test]
fn a_document_where_the_pages_do_not_resolve_is_signed_without_visible_signature_and_says_so() {
    for (pages, page_count) in [("-3--1", 2), ("2-5", 3)] {
        let (outcome, signer, terminal) = signed_with_the_pages(pages, page_count, &[A]);

        assert_eq!(outcome.exit_code, SUCCEEDED, "{pages} en {page_count}");
        let parameters = &signer.parameters.borrow()[0];
        assert!(parameters.is_empty(), "{parameters:?}");
        assert_eq!(
            the_json_of(&outcome)["documents"],
            json!([{"input": A, "output": signed_in_the_folder("a-firmado.pdf"), "warnings": ["pageNotFound"]}])
        );
        assert!(terminal.reported.borrow()[0].contains("sin firma visible"));
    }
}

#[test]
fn pages_that_are_not_the_page_syntax_fail_before_anything_is_signed() {
    let (outcome, signer, _) = signed_with_the_pages("--1", 3, &[A]);

    assert_eq!(outcome.exit_code, FAILED);
    assert!(said(&outcome).contains("--1"), "{}", said(&outcome));
    assert!(signer.signed.borrow().is_empty());
}

mod cut;
mod folders;
