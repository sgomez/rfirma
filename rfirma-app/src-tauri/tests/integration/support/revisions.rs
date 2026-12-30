//! Los PDF de varias revisiones de las pruebas de grada C: escribir objetos detrás de un PDF y firmar encima con el token.

use rfirma_lib::documents::domain::document::Document;
use rfirma_lib::identity::adapters::pkcs11::RealToken;
use rfirma_lib::identity::domain::certificate::TokenCertificate;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::signing::adapters::ffi::NativeBridge;
use rfirma_lib::signing::adapters::files::RealDocumentBytes;
use rfirma_lib::signing::adapters::isolate::Isolate;
use rfirma_lib::signing::application::session;
use rfirma_lib::signing::domain::SigningChoice;

use super::native_cycle::{library, PAGE_HEIGHT, PAGE_WIDTH, PIN};

pub(crate) const PAGES: u32 = 12;

pub(crate) fn the_isolate() -> Isolate {
    Isolate::start_with(|| NativeBridge::open_at(&library()))
}

pub(crate) fn page_number(page: u32) -> u32 {
    2 * page + 1
}

pub(crate) fn a_stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

/// Un PDF de doce páginas: la página N es el objeto 2N+1 y su contenido, el siguiente.
pub(crate) fn a_long_pdf() -> Vec<u8> {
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
pub(crate) fn with_objects(
    pdf: &[u8],
    objects: &[(u32, String)],
    previous: Option<usize>,
) -> Vec<u8> {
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

pub(crate) fn last_table_of(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(&pdf[pdf.len() - 64..]).into_owned();
    text.split("startxref")
        .last()
        .and_then(|tail| tail.split_whitespace().next())
        .and_then(|offset| offset.parse().ok())
        .expect("el PDF cierra con startxref")
}

pub(crate) fn rewriting(pdf: &[u8], number: u32, body: String) -> Vec<u8> {
    with_objects(pdf, &[(number, body)], Some(last_table_of(pdf)))
}

/// Firma con el token por la sesión de la firma local, como revisión incremental o como siempre.
pub(crate) fn signed_by(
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
