//! Prueba de grada C de la firma como revisión incremental y de la comparación de dos versiones de un PDF, contra el puente real y el token (ADR-0014).

#[path = "native_cycle/support.rs"]
mod support;

use rfirma_lib::documents::domain::document::Document;
use rfirma_lib::identity::adapters::pkcs11::RealToken;
use rfirma_lib::identity::domain::certificate::TokenCertificate;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::signing::adapters::ffi::NativeBridge;
use rfirma_lib::signing::adapters::files::RealDocumentBytes;
use rfirma_lib::signing::adapters::isolate::Isolate;
use rfirma_lib::signing::application::session;
use rfirma_lib::signing::domain::{
    PadesRect, Placement, ResolvedPages, SigningChoice, VersionExtension,
};
use rfirma_lib::signing::version_extension;

use support::{certificate_labelled, library, signing_certificate, PAGE_HEIGHT, PAGE_WIDTH, PIN};

const EXPIRED: &str = "FNMT-CADUCADO-99999999R";
const PAGES: u32 = 12;

fn the_isolate() -> Isolate {
    Isolate::start_with(|| NativeBridge::open_at(&library()))
}

fn page_number(page: u32) -> u32 {
    2 * page + 1
}

fn a_stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

/// Un PDF de doce páginas: la página N es el objeto 2N+1 y su contenido, el siguiente.
fn a_long_pdf() -> Vec<u8> {
    let kids: Vec<String> = (1..=PAGES)
        .map(|page| format!("{} 0 R", page_number(page)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {PAGES} >>",
            kids.join(" ")
        ),
    ];
    for page in 1..=PAGES {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
             /Resources << >> /Contents {} 0 R >>",
            page_number(page) + 1
        ));
        objects.push(a_stream("50 50 100 100 re f\n"));
    }
    let numbered: Vec<(u32, String)> = (1..).zip(objects).collect();
    with_objects(b"%PDF-1.7\n", &numbered, None)
}

/// Escribe los objetos detrás con una tabla clásica, encadenada a la anterior si la hay.
fn with_objects(pdf: &[u8], objects: &[(u32, String)], previous: Option<usize>) -> Vec<u8> {
    let mut out = pdf.to_vec();
    let mut table = "xref\n0 1\n0000000000 65535 f \n".to_owned();
    for (number, body) in objects {
        table.push_str(&format!("{number} 1\n{:010} 00000 n \n", out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = out.len();
    let chained = previous.map_or_else(String::new, |at| format!("/Prev {at}"));
    out.extend_from_slice(
        format!(
            "{table}trailer\n<< /Size 200 /Root 1 0 R {chained} >>\nstartxref\n{table_at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

fn last_table_of(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(&pdf[pdf.len() - 64..]).into_owned();
    text.split("startxref")
        .last()
        .and_then(|tail| tail.split_whitespace().next())
        .and_then(|offset| offset.parse().ok())
        .expect("el PDF cierra con startxref")
}

fn rewriting(pdf: &[u8], number: u32, body: String) -> Vec<u8> {
    with_objects(pdf, &[(number, body)], Some(last_table_of(pdf)))
}

fn invisible() -> SigningChoice {
    SigningChoice::for_the_site(false)
}

fn visible() -> SigningChoice {
    SigningChoice {
        placement: Some(Placement {
            rect: PadesRect {
                lower_left_x: 100,
                lower_left_y: 100,
                upper_right_x: 300,
                upper_right_y: 200,
            },
            pages: ResolvedPages::only_page(1),
        }),
        ..invisible()
    }
}

/// Firma con el token por la sesión de la firma local, como revisión incremental o como siempre.
fn signed_by(
    certificate: &TokenCertificate,
    pdf: &[u8],
    choice: &SigningChoice,
    incremental: bool,
) -> Vec<u8> {
    let directory = tempfile::tempdir().expect("debería haber directorio temporal");
    let path = directory.path().join("contrato.pdf");
    std::fs::write(&path, pdf).expect("el PDF debería escribirse");
    let isolate = the_isolate();
    let session = session::SigningSession::default();
    let document = session::DocumentToSign {
        handle: "contrato".to_owned(),
        document: Document::opened(path),
    };
    let begin = if incremental {
        session::begin_as_incremental_revision
    } else {
        session::begin
    };
    begin(
        &RealDocumentBytes,
        document,
        certificate,
        choice,
        &RealToken,
        &isolate,
        &session,
    )
    .unwrap_or_else(|failure| panic!("el ciclo debería abrirse: {failure:?}"));
    session::sign_on_token(&RealToken, &session, &ProtectedSecret::from_str(PIN))
        .unwrap_or_else(|failure| panic!("el token debería firmar: {failure:?}"));
    session::finish(&isolate, &session)
        .unwrap_or_else(|failure| panic!("la postfirma debería salir: {failure:?}"))
        .completed
        .into_signed_document()
}

fn revision(pdf: &[u8], choice: &SigningChoice) -> Vec<u8> {
    signed_by(&signing_certificate(), pdf, choice, true)
}

fn judged(previous: &[u8], next: &[u8]) -> VersionExtension {
    version_extension(previous, next, &the_isolate()).expect("el puente debería comparar")
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_first_signature_as_an_incremental_revision_starts_with_the_whole_original() {
    let original = a_long_pdf();

    let signed = revision(&original, &invisible());

    assert!(signed.starts_with(&original));
    assert_eq!(judged(&original, &signed), VersionExtension::Extends);
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn the_usual_first_signature_still_rewrites_the_document() {
    let original = a_long_pdf();

    let signed = signed_by(&signing_certificate(), &original, &invisible(), false);

    assert!(!signed.starts_with(&original));
    assert_eq!(
        judged(&original, &signed),
        VersionExtension::PreviousBytesLost
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn each_signature_extends_the_version_it_signs_over_an_expired_one_and_over_another_box() {
    let first = signed_by(&signing_certificate(), &a_long_pdf(), &visible(), false);
    let second = signed_by(&certificate_labelled(EXPIRED), &first, &invisible(), true);
    let third = revision(&second, &visible());

    assert_eq!(judged(&first, &second), VersionExtension::Extends);
    assert_eq!(judged(&second, &third), VersionExtension::Extends);
    assert_eq!(
        judged(&first, &third),
        VersionExtension::NotOneMoreSignature
    );
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn a_change_slipped_in_before_signing_is_told_on_the_last_page_of_a_long_document() {
    let original = revision(&a_long_pdf(), &visible());
    let last = page_number(PAGES);

    let repainted = rewriting(&original, last + 1, a_stream("0 0 595 842 re f\n"));
    let annotated = rewriting(
        &original,
        last,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
             /Resources << >> /Contents {} 0 R /Annots [<< /Type /Annot /Subtype /FreeText \
             /Rect [50 50 200 100] /Contents (otro importe) >>] >>",
            last + 1
        ),
    );

    for tampered in [repainted, annotated] {
        assert_eq!(
            judged(&original, &revision(&tampered, &invisible())),
            VersionExtension::ContentChanged
        );
    }
}

#[test]
#[ignore = "grada C: necesita el token y librfirma_crypto.so (just test-native)"]
fn what_the_bridge_cannot_compare_does_not_hold() {
    let verdict = judged(b"esto no es un PDF", b"esto no es un PDF, ni esto");

    assert_eq!(verdict, VersionExtension::NotComparable);
    assert!(!verdict.holds());
}
