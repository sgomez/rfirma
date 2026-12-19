//! La orden `masssign`: la Firma masiva por la línea de órdenes, varios PDF con un solo PIN y un resultado por documento (ADR-0041).

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::*;
use crate::desktop::domain::sign_arguments::MassSignArguments;
use crate::desktop::ports::BatchSigningFailure;
use crate::documents::domain::mass_signing::{
    signed_one_by_one, DocumentFailure, DocumentOutcome, MassDocument, MassSigning,
    MassSigningReport, MassSigningSteps, StepFailure, WriteRefusal,
};
use crate::site::domain::protocol::DocumentType;
use json_output::MassSigned;

const UNREADABLE: &str = "documentUnreadable";

pub(super) fn masssign(
    arguments: &[String],
    parsed: &MassSignArguments,
    ports: &CommandLinePorts,
) -> Outcome {
    if parsed.output.is_some() {
        return Outcome::not_yet_available("-o en masssign");
    }
    let parameters = match config::parameters_of(parsed.config.as_deref()) {
        Ok(parameters) => parameters,
        Err(reason) => return Outcome::failed(format!("rfirma: --config no se acepta ({reason})")),
    };
    let (signing, first_type) = the_list_of(&parsed.inputs, ports);
    let Some(first) = signing.documents().first() else {
        let mut stderr = skipped_lines(signing.skipped());
        stderr.push("rfirma: no hay ningún PDF que firmar entre los ficheros de -i".to_owned());
        return Outcome {
            exit_code: FAILED,
            stdout: Vec::new(),
            stderr,
        };
    };
    let document = WindowDocument {
        path: first.input(),
        detected: first_type,
        format: SignatureFormat::Pades,
    };
    let (certificate, typed_in_the_window) =
        match the_certificate_chosen_by(&parsed.selection, document, arguments, ports) {
            Ok(chosen) => chosen,
            Err(failed) => return failed,
        };
    let mut steps = CommandLineSteps {
        ports,
        parsed,
        parameters: &parameters,
        certificate: &certificate,
        typed_in_the_window: typed_in_the_window.as_ref(),
        secret: None,
    };
    let report = match signed_one_by_one(&signing, &mut steps) {
        Ok(report) => report,
        Err(reason) => {
            return Outcome::failed(format!(
                "rfirma: no se ha firmado ningún documento ({reason})"
            ))
        }
    };
    if report.signed() > 0 {
        ports.signer.remember(&certificate);
    }
    let stdout = match document_asked_by(arguments) {
        Some(Asked::Json) => json_output::compact(&MassSigned::of(&certificate, &report)),
        _ => Vec::new(),
    };
    Outcome {
        exit_code: if report.all_signed() {
            SUCCEEDED
        } else {
            PARTIALLY_SIGNED
        },
        stdout,
        stderr: summary_of(&report),
    }
}

fn the_list_of(inputs: &[String], ports: &CommandLinePorts) -> (MassSigning, DocumentType) {
    let mut documents = Vec::new();
    let mut skipped = 0;
    let mut first_type = DocumentType::Pdf;
    for input in inputs {
        let path = std::path::absolute(input).unwrap_or_else(|_| PathBuf::from(input));
        match ports.files.read(&path) {
            Ok(bytes) if shape_of(&bytes) != DetectedShape::Pdf => {
                skipped += 1;
                continue;
            }
            Ok(bytes) if documents.is_empty() => first_type = type_of(&bytes),
            _ => {}
        }
        documents.push(MassDocument::beside_its_original(path));
    }
    (MassSigning::of(documents, skipped), first_type)
}

struct CommandLineSteps<'a> {
    ports: &'a CommandLinePorts<'a>,
    parsed: &'a MassSignArguments,
    parameters: &'a BTreeMap<String, String>,
    certificate: &'a TokenCertificate,
    typed_in_the_window: Option<&'a ProtectedSecret>,
    secret: Option<ProtectedSecret>,
}

impl MassSigningSteps for CommandLineSteps<'_> {
    fn signed(&mut self, document: &MassDocument) -> Result<Vec<u8>, StepFailure> {
        let length = self
            .ports
            .files
            .read(document.input())
            .map_err(|detail| {
                StepFailure::Document(DocumentFailure {
                    situation: UNREADABLE.to_owned(),
                    detail,
                })
            })?
            .len();
        let request = CommandLineSigning {
            input: document.input(),
            certificate: self.certificate,
            format: SignatureFormat::Pades,
            operation: SignatureOperation::Sign,
            algorithm: self.parsed.algorithm,
            terminal: self.ports.terminal,
            parameters: self.parameters,
            document_length: length,
            password_fd: self.parsed.password_fd,
            descriptor: self.ports.descriptor,
            typed_in_the_window: self.typed_in_the_window,
        };
        self.ports
            .signer
            .sign_in_a_batch(&request, &mut self.secret)
            .map_err(|failure| match failure {
                BatchSigningFailure::Unopened(reason) => StepFailure::Unopened(reason),
                BatchSigningFailure::Document { situation, detail } => {
                    StepFailure::Document(DocumentFailure { situation, detail })
                }
            })
    }

    fn write_new(&mut self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
        self.ports.files.write_new(path, bytes)
    }

    fn finished(&mut self, position: usize, total: usize, outcome: &DocumentOutcome) {
        let name = outcome
            .input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let landing = match &outcome.result {
            Ok(output) => output.display().to_string(),
            Err(failure) => format!("sin firmar: {}", failure.detail),
        };
        self.ports
            .terminal
            .report(&format!("[{position}/{total}] {name} → {landing}"));
    }
}

fn summary_of(report: &MassSigningReport) -> Vec<String> {
    let mut lines = skipped_lines(report.skipped);
    let signed = report.signed();
    lines.push(format!(
        "rfirma: {signed} {} y {} sin firmar",
        if signed == 1 { "firmado" } else { "firmados" },
        report.outcomes.len() - signed
    ));
    lines
}

fn skipped_lines(skipped: usize) -> Vec<String> {
    match skipped {
        0 => Vec::new(),
        1 => vec!["rfirma: 1 fichero no es PDF y se ha saltado".to_owned()],
        many => vec![format!(
            "rfirma: {many} ficheros no son PDF y se han saltado"
        )],
    }
}
