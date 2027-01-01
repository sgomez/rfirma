//! La orden `masssign`: la Firma en lote por la línea de órdenes, varios PDF con un solo PIN y un resultado por documento (ADR-0041).

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use super::*;
use crate::desktop::domain::sign_arguments::MassSignArguments;
use crate::desktop::ports::BatchSigningFailure;
use crate::documents::domain::mass_signing::{
    signed_one_by_one, DocumentFailure, DocumentOutcome, MassDocument, MassSigning,
    MassSigningReport, MassSigningSteps, StepFailure, WriteRefusal,
};
use crate::signing::domain::{AdmissibleDocument, Waivers};
use crate::site::domain::protocol::{forget_the_box, DocumentType};
use json_output::MassSigned;

const UNREADABLE: &str = "documentUnreadable";
const PAGE_NOT_FOUND: &str = "pageNotFound";

pub(super) fn masssign(
    arguments: &[String],
    parsed: &MassSignArguments,
    ports: &CommandLinePorts,
) -> Outcome {
    let parameters = match config::parameters_of(parsed.config.as_deref()) {
        Ok(parameters) => parameters,
        Err(reason) => return Outcome::failed(format!("rfirma: --config no se acepta ({reason})")),
    };
    if let Err(reason) = config::pages_of(&parameters) {
        return Outcome::failed(format!("rfirma: --config no se acepta ({reason})"));
    }
    let destination = parsed.output.as_deref().map(absolute);
    if let Some(destination) = &destination {
        if let Some(refusal) = destination_refusal(destination, &parsed.inputs, ports) {
            return refusal;
        }
    }
    let listed = the_list_of(&parsed.inputs, destination.as_deref(), &parameters, ports);
    let Some((first, first_type)) = listed.first_admitted else {
        let mut stderr = listed.unwalked;
        stderr.extend(skipped_lines(listed.signing.skipped()));
        stderr.extend(listed.rejections);
        stderr.push("rfirma: no hay ningún PDF que firmar entre los ficheros de -i".to_owned());
        return Outcome {
            exit_code: FAILED,
            stdout: Vec::new(),
            stderr,
        };
    };
    for line in &listed.unwalked {
        ports.terminal.report(line);
    }
    if listed.with_signatures > 0 {
        ports
            .terminal
            .report(&previous_signatures_line(listed.with_signatures));
    }
    let signing = listed.signing;
    let document = WindowDocument {
        path: &first,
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
        prepared: &listed.prepared,
        certificate: &certificate,
        typed_in_the_window: typed_in_the_window.as_ref(),
        secret: None,
    };
    ports.terminal.watch_for_interruptions();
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
        exit_code: if report.stopped {
            INTERRUPTED
        } else if report.all_signed() && listed.unwalked.is_empty() {
            SUCCEEDED
        } else {
            PARTIALLY_SIGNED
        },
        stdout,
        stderr: summary_of(&report),
    }
}

enum Prepared {
    Rejected(DocumentFailure),
    Admitted {
        parameters: BTreeMap<String, String>,
        warnings: Vec<String>,
    },
}

struct Listed {
    signing: MassSigning,
    prepared: BTreeMap<PathBuf, Prepared>,
    first_admitted: Option<(PathBuf, DocumentType)>,
    with_signatures: usize,
    rejections: Vec<String>,
    unwalked: Vec<String>,
}

fn absolute(path: &str) -> PathBuf {
    let given = Path::new(path);
    if given.has_root() && !given.is_absolute() {
        return given.to_path_buf();
    }
    std::path::absolute(given).unwrap_or_else(|_| given.to_path_buf())
}

fn destination_refusal(
    destination: &Path,
    inputs: &[String],
    ports: &CommandLinePorts,
) -> Option<Outcome> {
    let canonical = ports.files.canonical(destination);
    let inside = inputs.iter().map(|input| absolute(input)).any(|input| {
        ports.files.is_folder(&input) && canonical.starts_with(ports.files.canonical(&input))
    });
    if inside {
        return Some(Outcome::refused_with(
            "-o no puede estar dentro de una carpeta de -i",
        ));
    }
    if !ports.files.is_folder(destination) {
        return Some(Outcome::failed(format!(
            "rfirma: la carpeta de -o no existe: {}",
            destination.display()
        )));
    }
    None
}

type Candidate = (PathBuf, Option<(String, PathBuf)>);

fn candidates_of(
    path: PathBuf,
    ports: &CommandLinePorts,
    unwalked: &mut Vec<String>,
) -> Vec<Candidate> {
    if !ports.files.is_folder(&path) {
        return vec![(path, None)];
    }
    let entered = ports
        .files
        .canonical(&path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let walk = ports.files.files_under(&path);
    unwalked.extend(walk.unreadable.into_iter().map(|(folder, detail)| {
        format!(
            "rfirma: no se ha podido recorrer {}: {detail}",
            folder.display()
        )
    }));
    walk.files
        .into_iter()
        .map(|file| {
            let relative = file.strip_prefix(&path).unwrap_or(&file).to_path_buf();
            (file, Some((entered.clone(), relative)))
        })
        .collect()
}

fn the_list_of(
    inputs: &[String],
    destination: Option<&Path>,
    parameters: &BTreeMap<String, String>,
    ports: &CommandLinePorts,
) -> Listed {
    let mut documents = Vec::new();
    let mut skipped = 0;
    let mut listed = Listed {
        signing: MassSigning::default(),
        prepared: BTreeMap::new(),
        first_admitted: None,
        with_signatures: 0,
        rejections: Vec::new(),
        unwalked: Vec::new(),
    };
    let mut seen = HashSet::new();
    let mut unwalked = Vec::new();
    let candidates: Vec<Candidate> = inputs
        .iter()
        .flat_map(|input| candidates_of(absolute(input), ports, &mut unwalked))
        .collect();
    listed.unwalked = unwalked;
    for (path, inside) in candidates {
        if !seen.insert(ports.files.canonical(&path)) {
            continue;
        }
        let prepared = match ports.files.read(&path) {
            Ok(bytes) if shape_of(&bytes) != DetectedShape::Pdf => {
                skipped += 1;
                continue;
            }
            Ok(bytes) => {
                let (prepared, had_signatures) = prepared_from(&bytes, parameters, ports);
                listed.with_signatures += usize::from(had_signatures);
                if matches!(prepared, Prepared::Admitted { .. }) && listed.first_admitted.is_none()
                {
                    listed.first_admitted = Some((path.clone(), type_of(&bytes)));
                }
                prepared
            }
            Err(detail) => Prepared::Rejected(DocumentFailure {
                situation: UNREADABLE.to_owned(),
                detail,
            }),
        };
        if let Prepared::Rejected(failure) = &prepared {
            listed
                .rejections
                .push(format!("rfirma: {}: {}", path.display(), failure.detail));
        }
        listed.prepared.insert(path.clone(), prepared);
        documents.push(match destination {
            Some(destination) => MassDocument::in_destination(
                path,
                destination,
                inside
                    .as_ref()
                    .map(|(name, relative)| (name.as_str(), relative.as_path())),
            ),
            None => MassDocument::beside_its_original(path),
        });
    }
    listed.signing = MassSigning::of(documents, skipped);
    listed
}

fn prepared_from(
    bytes: &[u8],
    parameters: &BTreeMap<String, String>,
    ports: &CommandLinePorts,
) -> (Prepared, bool) {
    let waivers = Waivers::declared_in(
        parameters
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    );
    if let Err(refusal) = AdmissibleDocument::check_waiving(bytes, waivers) {
        return (
            Prepared::Rejected(DocumentFailure {
                situation: refusal.situation().to_owned(),
                detail: refusal.to_string(),
            }),
            false,
        );
    }
    let signatures = match ports.reader.signatures_in(bytes) {
        Ok(signatures) => signatures,
        Err(detail) => {
            return (
                Prepared::Rejected(DocumentFailure {
                    situation: UNREADABLE.to_owned(),
                    detail,
                }),
                false,
            )
        }
    };
    if let Err(refusal) = signatures.without_problems() {
        return (
            Prepared::Rejected(DocumentFailure {
                situation: refusal.situation().to_owned(),
                detail: refusal.to_string(),
            }),
            false,
        );
    }
    let had_signatures = signatures.count() > 0;
    let resolved = config::with_the_pages_resolved(parameters.clone(), || {
        signatures
            .page_count()
            .ok_or_else(|| "no se sabe cuántas páginas tiene el documento".to_owned())
    });
    let prepared = match resolved {
        Ok(parameters) => Prepared::Admitted {
            parameters,
            warnings: Vec::new(),
        },
        Err(_) => {
            let mut without_the_box = parameters.clone();
            forget_the_box(&mut without_the_box);
            Prepared::Admitted {
                parameters: without_the_box,
                warnings: vec![PAGE_NOT_FOUND.to_owned()],
            }
        }
    };
    (prepared, had_signatures)
}

struct CommandLineSteps<'a> {
    ports: &'a CommandLinePorts<'a>,
    parsed: &'a MassSignArguments,
    prepared: &'a BTreeMap<PathBuf, Prepared>,
    certificate: &'a TokenCertificate,
    typed_in_the_window: Option<&'a ProtectedSecret>,
    secret: Option<ProtectedSecret>,
}

impl MassSigningSteps for CommandLineSteps<'_> {
    fn signed(&mut self, document: &MassDocument) -> Result<Vec<u8>, StepFailure> {
        let parameters = match self.prepared.get(document.input()) {
            Some(Prepared::Admitted { parameters, .. }) => parameters,
            Some(Prepared::Rejected(failure)) => {
                return Err(StepFailure::Document(failure.clone()))
            }
            None => unreachable!("todo documento de la lista se prepara antes"),
        };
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
            parameters,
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
                    StepFailure::of_the_document(DocumentFailure { situation, detail })
                }
            })
    }

    fn warnings_of(&mut self, document: &MassDocument) -> Vec<String> {
        match self.prepared.get(document.input()) {
            Some(Prepared::Admitted { warnings, .. }) => warnings.clone(),
            _ => Vec::new(),
        }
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
        let warning = if outcome
            .warnings
            .iter()
            .any(|warning| warning == PAGE_NOT_FOUND)
        {
            " (sin firma visible: las páginas no se resuelven en este documento)"
        } else {
            ""
        };
        self.ports
            .terminal
            .report(&format!("[{position}/{total}] {name} → {landing}{warning}"));
    }

    fn stop_requested(&mut self) -> bool {
        self.ports.terminal.interrupted()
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

fn previous_signatures_line(count: usize) -> String {
    match count {
        1 => "rfirma: 1 documento ya trae firmas previas y se firma igualmente".to_owned(),
        many => format!("rfirma: {many} documentos ya traen firmas previas y se firman igualmente"),
    }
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
