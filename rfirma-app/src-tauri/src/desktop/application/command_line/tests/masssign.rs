use serde_json::{json, Value};

use super::schema::conforming_json;
use super::*;
use crate::desktop::ports::BatchSigningFailure;

const A: &str = "/carpeta/a.pdf";
const B: &str = "/carpeta/b.pdf";

#[derive(Default)]
struct BatchSigner {
    signed: RefCell<Vec<PathBuf>>,
    failing: Vec<&'static str>,
    unopened: bool,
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

fn masssigned_with(
    words: &[&str],
    files: &FilesInMemory,
    signer: &BatchSigner,
    terminal: &ReportingTerminal,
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
        reader: &Untouched,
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
            {"input": B, "output": "/carpeta/b-firmado.pdf"},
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
        json!([{"input": A, "output": "/carpeta/a-firmado.pdf"}])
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
    assert_eq!(reported[0], "[1/2] a.pdf → /carpeta/a-firmado.pdf");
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
