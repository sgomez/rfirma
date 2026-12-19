//! Lo que saca `masssign --json`: el certificado y el formato, y de cada documento su firmado o el motivo de que no se firmara.

use std::path::Path;

use serde::Serialize;

use super::{official_name_of, CertificateOutput, SigningCertificate};
use crate::documents::domain::mass_signing::MassSigningReport;
use crate::identity::domain::certificate::TokenCertificate;
use crate::signing::domain::bridge::Format;

#[derive(Serialize)]
pub(in super::super) struct MassSigned {
    format: &'static str,
    certificate: SigningCertificate,
    documents: Vec<MassSignedDocument>,
    skipped: usize,
}

#[derive(Serialize)]
struct MassSignedDocument {
    input: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
}

impl MassSigned {
    pub(in super::super) fn of(certificate: &TokenCertificate, report: &MassSigningReport) -> Self {
        Self {
            format: official_name_of(Format::Pades),
            certificate: SigningCertificate {
                alias: certificate.reference().label().to_owned(),
                certificate: CertificateOutput::of(certificate),
            },
            documents: report
                .outcomes
                .iter()
                .map(|outcome| MassSignedDocument {
                    input: shown(&outcome.input),
                    output: outcome.result.as_ref().ok().map(|output| shown(output)),
                    failure: outcome
                        .result
                        .as_ref()
                        .err()
                        .map(|failure| failure.situation.clone()),
                    warnings: outcome.warnings.clone(),
                })
                .collect(),
            skipped: report.skipped,
        }
    }
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
