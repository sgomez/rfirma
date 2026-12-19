//! Prueba de grada C de la orden `verify` contra el puente real y las muestras de `testdata/` (ADR-0014).

#[path = "native_cycle/support.rs"]
mod support;

#[path = "command_line_verify/json.rs"]
mod json;
#[path = "command_line/schema.rs"]
mod schema;

use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, Utc};
use rfirma_lib::desktop::adapters::command_line_ports::{
    DiskFiles, EngineReading, NativeEngine, NativeFilter, NativeVerifier,
};
use rfirma_lib::desktop::adapters::handover::SpawnedDesktop;
use rfirma_lib::desktop::adapters::terminal::{ProcessDescriptors, ProcessTerminal, SeenStores};
use rfirma_lib::desktop::application::command_line::{
    attend, CommandLinePorts, Outcome, SUCCEEDED, UNKNOWN_FORMAT,
};
use rfirma_lib::desktop::ports::{
    BatchSigningFailure, CommandLineSigning, DocumentSigner, GraphicalPicker, LocalTimeZone,
    WindowChoice, WindowDocument, WindowOffer,
};
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::identity::domain::certificate::{CertificateRef, TokenCertificate};
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation, XadesVariant};

use support::{
    a_cycle_of, a_cycle_signed_by, a_one_page_pdf, certificate_labelled,
    ecdsa_composed_for_the_ec_certificate, ACTIVE_EC, CHALLENGE, LARGE_RSA, PIN,
};

fn sample(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(relative)
}

struct NeverSigns;

impl GraphicalPicker for NeverSigns {
    fn has_a_display(&self) -> bool {
        panic!("verify no abre la ventana de sede")
    }

    fn chosen(
        &self,
        document: WindowDocument<'_>,
        _offer: WindowOffer<'_>,
    ) -> Result<WindowChoice, String> {
        panic!("verify no elige certificado para {:?}", document.path)
    }
}

impl DocumentSigner for NeverSigns {
    fn sign(&self, request: &CommandLineSigning<'_>) -> Result<Vec<u8>, String> {
        panic!("verify no firma {}", request.input.display())
    }

    fn sign_in_a_batch(
        &self,
        request: &CommandLineSigning<'_>,
        _secret: &mut Option<ProtectedSecret>,
    ) -> Result<Vec<u8>, BatchSigningFailure> {
        panic!("verify no firma {}", request.input.display())
    }

    fn remember(&self, _certificate: &TokenCertificate) {
        panic!("verify no recuerda certificados")
    }

    fn remembered(&self) -> Option<CertificateRef> {
        None
    }
}

/// La hora de Madrid en verano, para que la fecha declarada no dependa de la máquina.
struct SummerInMadrid;

impl LocalTimeZone for SummerInMadrid {
    fn offset_at(&self, _instant: DateTime<Utc>) -> FixedOffset {
        FixedOffset::east_opt(2 * 3600).expect("+02:00 es un desplazamiento")
    }
}

fn verified(path: &Path) -> Outcome {
    attended(&["verify", "-i", &path.display().to_string()])
}

fn attended(words: &[&str]) -> Outcome {
    let arguments: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    attend(
        &arguments,
        &CommandLinePorts {
            stores: &SeenStores::over(Vec::new()),
            terminal: &ProcessTerminal,
            descriptor: &ProcessDescriptors,
            desktop: &SpawnedDesktop,
            filter: &NativeFilter,
            files: &DiskFiles,
            verifier: &NativeVerifier,
            reader: &EngineReading::over(&NativeEngine),
            time_zone: &SummerInMadrid,
            language: rfirma_lib::signing::domain::Language::Spanish,
            platform: rfirma_lib::desktop::adapters::paths::Platform::Linux,
            signer: &NeverSigns,
            window: &NeverSigns,
            sha1_allowed: false,
        },
    )
}

fn printed_lines(outcome: &Outcome) -> Vec<String> {
    assert_eq!(
        outcome.exit_code, SUCCEEDED,
        "verify sale con 0 sea cual sea la firma: {:?}",
        outcome.stderr
    );
    String::from_utf8(outcome.stdout.clone())
        .expect("la salida es UTF-8")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// La firma CAdES implícita de referencia con un byte de su contenido cambiado.
fn a_tampered_cades() -> PathBuf {
    let challenge = std::fs::read(sample("reference/challenge.bin")).expect("el reto se lee");
    let mut signature =
        std::fs::read(sample("reference/cades-implicit.p7s")).expect("la firma se lee");
    let at = signature
        .windows(challenge.len())
        .position(|window| window == challenge)
        .expect("la firma implícita lleva el reto dentro");
    signature[at] ^= 0xff;
    let tampered = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-tampered.p7s");
    std::fs::write(&tampered, signature).expect("la firma manipulada se escribe");
    tampered
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_valid_signature_prints_firma_valida() {
    for valid in [
        "reference/cades-implicit.p7s",
        "reference/xades-enveloping.xml",
        "reference/facturae.xsig",
    ] {
        let lines = printed_lines(&verified(&sample(valid)));

        assert_eq!(lines, ["Firma valida"], "{valid}");
    }
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_pades_signed_with_the_token_prints_firma_valida() {
    let signed = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-signed.pdf");
    std::fs::write(&path, signed).expect("el PDF firmado se escribe");

    assert_eq!(printed_lines(&verified(&path)), ["Firma valida"]);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_xades_signed_with_sha1_with_the_token_prints_firma_valida() {
    let document = std::fs::read(sample("reference/document.xml")).expect("el XML se lee");
    let signed = a_cycle_of(
        Format::Xades(XadesVariant::Enveloping),
        SignatureAlgorithm::Sha1Rsa,
        &document,
        SignatureOperation::Sign,
        &[],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-sha1.xsig");
    std::fs::write(&path, signed).expect("el XAdES con SHA-1 se escribe");

    assert_eq!(printed_lines(&verified(&path)), ["Firma valida"]);
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_tampered_signature_prints_that_it_does_not_hold_and_ends_with_zero() {
    let lines = printed_lines(&verified(&a_tampered_cades()));

    assert!(
        lines.iter().all(|line| line.starts_with("Firma no valida")),
        "{lines:?}"
    );
    assert!(!lines.is_empty());
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_signature_with_an_expired_certificate_is_not_valid() {
    let lines = printed_lines(&verified(&sample(
        "previous-signatures/pades-long-term-expired.pdf",
    )));

    assert!(
        lines.contains(&"Firma no valida: existe un certificado de firma caducado".to_owned()),
        "{lines:?}"
    );
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_file_without_signatures_prints_that_it_has_none() {
    let lines = printed_lines(&verified(&sample("reference/document.xml")));

    assert_eq!(
        lines,
        ["Firma no valida: no se encuentra la firma dentro del documento"]
    );
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_file_of_no_signature_format_prints_its_result() {
    let lines = printed_lines(&verified(&sample("reference/challenge.bin")));

    assert_eq!(lines, [UNKNOWN_FORMAT]);
}

fn a_pdf_signed_twice_with_the_token() -> PathBuf {
    let signed = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let twice = a_cycle_of(
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &signed,
        SignatureOperation::Sign,
        &[],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-signed-twice.pdf");
    std::fs::write(&path, twice).expect("el PDF firmado dos veces se escribe");
    path
}

/// Una firma CAdES implícita hecha con el certificado de curva elíptica del token.
fn a_cades_signed_with_the_ec_certificate() -> PathBuf {
    let certificate = certificate_labelled(ACTIVE_EC);
    let signed = a_cycle_signed_by(
        &certificate,
        PIN,
        Format::Cades,
        ecdsa_composed_for_the_ec_certificate(&certificate),
        CHALLENGE,
        SignatureOperation::Sign,
        &[("mode", "implicit")],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-ecdsa.p7s");
    std::fs::write(&path, signed).expect("la firma ECDSA se escribe");
    path
}

/// Una firma CAdES implícita hecha con la clave RSA de 4096 bits del token.
fn a_cades_signed_with_the_4096_bit_rsa_certificate() -> PathBuf {
    let signed = a_cycle_signed_by(
        &certificate_labelled(LARGE_RSA),
        PIN,
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        CHALLENGE,
        SignatureOperation::Sign,
        &[("mode", "implicit")],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-rsa-4096.p7s");
    std::fs::write(&path, signed).expect("la firma RSA 4096 se escribe");
    path
}

/// Las líneas con el día de la firma, que es el de una firma recién hecha, comprobado y con un marcador.
fn with_the_signing_day_checked(lines: Vec<String>, since: DateTime<Utc>) -> Vec<String> {
    let local_day = |instant: DateTime<Utc>| {
        instant
            .with_timezone(&FixedOffset::east_opt(2 * 3600).expect("+02:00 es un desplazamiento"))
            .format("%Y-%m-%d")
            .to_string()
    };
    let (first, last) = (local_day(since), local_day(Utc::now()));
    lines
        .into_iter()
        .map(|line| match line.rsplit_once(" · ") {
            Some((head, day)) if day == first || day == last => {
                format!("{head} · <día de la firma>")
            }
            _ => line,
        })
        .collect()
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_prints_the_validity_the_format_and_a_sheet_per_signature_of_a_pdf() {
    let since = Utc::now();
    let path = a_pdf_signed_twice_with_the_token();

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "--verbose"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "PAdES · 2 firmas",
            "",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
        ]
    );
}

fn a_pdf_signed_by_the_legal_entity_representative() -> PathBuf {
    let signed = a_cycle_signed_by(
        &certificate_labelled("FNMT-REPRESENTANTE-PJ"),
        PIN,
        Format::Pades,
        SignatureAlgorithm::Sha256Rsa,
        &a_one_page_pdf(),
        SignatureOperation::Sign,
        &[],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-representative.pdf");
    std::fs::write(&path, signed).expect("el PDF del representante se escribe");
    path
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_names_the_entity_on_whose_behalf_a_representative_signs() {
    let since = Utc::now();
    let path = a_pdf_signed_by_the_legal_entity_representative();

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "-v"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "PAdES · 1 firma",
            "",
            "✓ NOMBRE APELLIDOUNO · por ENTIDAD DE PRUEBAS · <día de la firma>",
        ]
    );
}

fn a_cades_cosigned_with_the_token() -> PathBuf {
    let challenge = std::fs::read(sample("reference/challenge.bin")).expect("el reto se lee");
    let signed = a_cycle_of(
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        &challenge,
        SignatureOperation::Sign,
        &[("mode", "implicit")],
    );
    let cosigned = a_cycle_of(
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        &signed,
        SignatureOperation::Cosign,
        &[("mode", "implicit")],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-cosigned.csig");
    std::fs::write(&path, cosigned).expect("el CAdES cofirmado se escribe");
    path
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_prints_the_format_and_a_sheet_per_cosignature_of_a_cades() {
    let since = Utc::now();
    let path = a_cades_cosigned_with_the_token();

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "-v"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "CAdES · 2 firmas",
            "",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
        ]
    );
}

fn a_cades_countersigned_with_the_token() -> PathBuf {
    let challenge = std::fs::read(sample("reference/challenge.bin")).expect("el reto se lee");
    let signed = a_cycle_of(
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        &challenge,
        SignatureOperation::Sign,
        &[("mode", "implicit")],
    );
    let countersigned = a_cycle_of(
        Format::Cades,
        SignatureAlgorithm::Sha256Rsa,
        &signed,
        SignatureOperation::Countersign,
        &[("target", "tree")],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-countersigned.csig");
    std::fs::write(&path, countersigned).expect("el CAdES contrafirmado se escribe");
    path
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_prints_the_countersignature_of_a_cades_inside_the_signature_it_countersigns() {
    let since = Utc::now();
    let path = a_cades_countersigned_with_the_token();

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "-v"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "CAdES · 1 firma · 1 contrafirma",
            "",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
            "    ✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
        ]
    );
}

fn a_xades_countersigned_with_the_token() -> PathBuf {
    let challenge = std::fs::read(sample("reference/document.xml")).expect("el XML se lee");
    let signed = a_cycle_of(
        Format::Xades(XadesVariant::Enveloping),
        SignatureAlgorithm::Sha256Rsa,
        &challenge,
        SignatureOperation::Sign,
        &[],
    );
    let countersigned = a_cycle_of(
        Format::Xades(XadesVariant::Enveloping),
        SignatureAlgorithm::Sha256Rsa,
        &signed,
        SignatureOperation::Countersign,
        &[("target", "tree")],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-countersigned.xsig");
    std::fs::write(&path, countersigned).expect("el XAdES contrafirmado se escribe");
    path
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_prints_the_countersignature_of_a_xades_inside_the_signature_it_countersigns() {
    let since = Utc::now();
    let path = a_xades_countersigned_with_the_token();

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "-v"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "XAdES · 1 firma · 1 contrafirma",
            "",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
            "    ✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
        ]
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn verbose_prints_the_format_and_the_sheet_of_a_signed_invoice() {
    let since = Utc::now();
    let invoice = std::fs::read(sample("reference/invoice.xml")).expect("la factura se lee");
    let signed = a_cycle_of(
        Format::FacturaE,
        SignatureAlgorithm::Sha256Rsa,
        &invoice,
        SignatureOperation::Sign,
        &[],
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verify-invoice.xsig");
    std::fs::write(&path, signed).expect("la factura firmada se escribe");

    let outcome = attended(&["verify", "-i", &path.display().to_string(), "-v"]);

    assert!(outcome.stderr.is_empty(), "{:?}", outcome.stderr);
    assert_eq!(
        with_the_signing_day_checked(printed_lines(&outcome), since),
        [
            "FacturaE · 1 firma",
            "",
            "✓ EIDAS CERTIFICADO PRUEBAS · <día de la firma>",
        ]
    );
}
