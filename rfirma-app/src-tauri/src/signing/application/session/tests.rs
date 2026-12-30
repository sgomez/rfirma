mod engine;

use super::{
    admitted_bytes, begin, begin_as_incremental_revision, cancel, config_for, finish, is_live,
    note_delivered, previous_signatures_in, sign_on_token, signed_document,
    signed_document_signatures_in, signed_folder, take_signed_cycle, CycleFailure, DocumentToSign,
    SigningSession,
};
use crate::crossing::Failure;
use crate::documents::domain::document::Document;
use crate::identity::application::tests::{
    a_certificate, a_usable_certificate, an_rsa_certificate, NoToken, TestAuthority,
};
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::{CertificateRef, TokenCertificate};
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::signing::adapters::orders::{PlacementOrder, SigningOrder};
use crate::signing::application::tests::{
    an_order, ABridgeThatSigns, AnEngineThatReports, AnIsolateWith, DocumentsInMemory, NoIsolate,
};
use crate::signing::domain::{
    Format, PageSet, ResolvedPages, SignatureConfig, SigningChoice, Waivers,
};
use base64::Engine;
use serde_json::json;

fn chosen(order: &SigningOrder) -> SigningChoice {
    order.choice().expect("el recuadro cabe")
}

const SOURCE: &str = include_str!("../session.rs");

fn production_half() -> &'static str {
    half_of(SOURCE)
}

fn half_of(source: &'static str) -> &'static str {
    source
}

#[test]
fn the_pin_is_never_kept_in_the_half_open_cycle() {
    let session = production_half()
        .split_once("struct InFlight {")
        .expect("la sesión sigue aquí")
        .1
        .split_once("\n}")
        .expect("y tiene cuerpo")
        .0;

    assert!(
        !session.contains("pin"),
        "el PIN se está guardando: {session}"
    );
}

#[test]
fn the_seal_travels_apart_from_the_cycle_that_issued_it() {
    // ADR-0016.
    let session = production_half()
        .split_once("struct InFlight {")
        .expect("la sesión sigue aquí")
        .1;

    assert!(session.contains("seal: SessionSeal"));
}

/// La orden que entrega el firmado: la postfirma compone, y es aquí donde se decide qué se anota.
const THE_ORDERS: &str = include_str!("../../adapters/tauri.rs");

#[test]
fn a_document_that_is_not_remembered_gets_no_row_when_it_is_signed() {
    let postsign = THE_ORDERS
        .split_once("pub fn finish_signing(")
        .expect("la postfirma sigue aqui")
        .1;
    let before_the_row = postsign
        .split_once("documents.note_signed(")
        .expect("la postfirma anota la fila")
        .0;

    assert!(
        before_the_row.contains("if documents.is_remembered(&signed.handle) {"),
        "la fila del firmado se escribe sin preguntar si el documento se recuerda"
    );
}

#[test]
fn only_the_postsign_remembers_the_certificate() {
    assert_eq!(
        THE_ORDERS.matches("remember_the_certificate(").count(),
        1,
        "se recuerda desde un solo sitio"
    );
    let postsign = THE_ORDERS
        .split_once("pub fn finish_signing(")
        .expect("la postfirma sigue aqui")
        .1;
    assert!(
        postsign.contains("remember_the_certificate("),
        "y ese sitio es la postfirma"
    );
}

#[test]
fn the_geometry_of_the_order_becomes_pades_points() {
    let certificate = a_certificate("FIRMA", &[]);

    let config = config_for(&chosen(&an_order()), &certificate).expect("el recuadro cabe");

    let placement = config.placement.expect("la ventana coloco el recuadro");
    assert_eq!(placement.pages, ResolvedPages::only_page(1));
    assert_eq!(placement.rect.lower_left_x, 72);
    assert_eq!(placement.rect.upper_right_y, 600);
}

#[test]
fn the_text_of_the_box_is_left_to_the_site() {
    let certificate = a_certificate("FIRMA", &[]);

    let config =
        config_for(&SigningChoice::for_the_site(false), &certificate).expect("sin recuadro");

    let params = config.extra_params();
    assert!(
        !params.contains_key("layer2Text") && !params.contains_key("layer2FontSize"),
        "{params:?}"
    );
}

#[test]
fn a_box_outside_the_page_is_refused_instead_of_being_clipped_in_silence() {
    let order = SigningOrder {
        placement: Some(PlacementOrder {
            rect: [72.0, 500.0, 900.0, 600.0],
            ..an_order().placement.expect("el andamio trae recuadro")
        }),
        ..an_order()
    };

    let failure = order.choice().expect_err("se sale");

    assert_eq!(Failure::from(failure).situation, "boxOutOfPage");
}

fn an_order_outside_the_page_over(pages: PageSet) -> SigningOrder {
    SigningOrder {
        placement: Some(PlacementOrder {
            rect: [72.0, 500.0, 900.0, 600.0],
            pages,
            ..an_order().placement.expect("el andamio trae recuadro")
        }),
        ..an_order()
    }
}

#[test]
fn a_box_outside_the_first_page_is_accepted_when_the_set_has_several_pages() {
    for (pages, resolved) in [
        (PageSet::All, ResolvedPages::All),
        (
            PageSet::only([1, 2]).expect("hay paginas"),
            ResolvedPages::Only([1, 2].into()),
        ),
    ] {
        let order = an_order_outside_the_page_over(pages);

        let choice = order.choice().expect("el puente descarta las paginas");

        let placement = choice.placement.expect("hay colocacion");
        assert_eq!(placement.pages, resolved);
        assert_eq!(placement.rect.upper_right_x, 900);
    }
}

#[test]
fn a_box_outside_the_only_page_is_still_refused() {
    let order = an_order_outside_the_page_over(PageSet::only_page(2));

    let failure = order.choice().expect_err("se sale");

    assert_eq!(Failure::from(failure).situation, "boxOutOfPage");
}

#[test]
fn there_is_nothing_to_finish_when_no_cycle_was_started() {
    let session = SigningSession::default();

    let Err(failure) = take_signed_cycle(&session) else {
        panic!("no hay ciclo abierto que llevarse");
    };

    assert_eq!(Failure::from(failure).situation, "unknown");
}

#[test]
fn there_is_nothing_to_open_before_the_first_signature_of_the_session() {
    let session = SigningSession::default();

    let Err(failure) = signed_document(&session) else {
        panic!("no se ha firmado nada todavia");
    };
    assert_eq!(Failure::from(failure).situation, "unknown");
    assert!(signed_folder(&session).is_err());
}

#[test]
fn the_two_openers_read_the_landing_the_postsign_left_behind() {
    let session = SigningSession::default();
    let folder = tempfile::tempdir().expect("deberia haber temporal");
    let landing = folder.path().join("contrato-firmado.pdf");
    note_delivered(&session, landing.clone());

    assert_eq!(signed_document(&session).expect("hay firmado"), landing);
    assert_eq!(signed_folder(&session).expect("y carpeta"), folder.path());
}

#[test]
fn a_session_with_no_open_cycle_is_not_live() {
    assert!(!is_live(&SigningSession::default()));
}

#[test]
fn a_cancelled_session_is_not_live_either() {
    let session = SigningSession::default();

    cancel(&session);

    assert!(!is_live(&session));
}

#[test]
fn the_remembered_landing_never_leaves_the_backend() {
    let crossing = production_half()
        .split_once("pub struct SigningSession {")
        .expect("la sesion sigue aqui")
        .1
        .split_once("\n}")
        .expect("y tiene cuerpo")
        .0;

    assert!(
        crossing.contains("delivered"),
        "la sesion tiene que recordar donde cayo el firmado: {crossing}"
    );
    assert!(
        !crossing.contains("Serialize"),
        "la sesion no se serializa: si cruzara, cruzaria una ruta del anfitrion"
    );
}

#[test]
fn what_is_not_a_pdf_is_refused_before_the_pin() {
    let other = "/home/quien/Contratos/hoja.ods";
    let files = DocumentsInMemory::default().with(other, b"PK\x03\x04");

    let failure = admitted_bytes(
        &files,
        &Document::opened(other),
        Format::Pades,
        Waivers::NONE,
    )
    .expect_err("no es un PDF que firmar");

    assert_eq!(Failure::from(failure).situation, "notAPdf");
}

#[test]
fn a_document_that_is_gone_is_told_apart_from_one_that_is_not_a_pdf() {
    let failure = admitted_bytes(
        &DocumentsInMemory::default(),
        &Document::opened("/home/quien/Contratos/no-esta.pdf"),
        Format::Pades,
        Waivers::NONE,
    )
    .expect_err("no esta");

    assert_eq!(Failure::from(failure).situation, "documentUnreadable");
}

#[test]
fn a_signature_cannot_begin_on_a_document_that_is_not_open() {
    let order = an_order();

    let failure = begin(
        &DocumentsInMemory::default(),
        DocumentToSign {
            handle: order.document.clone(),
            document: Document::opened("/run/user/1000/doc/1e8b83b9/no-esta.pdf"),
        },
        &a_certificate("FIRMA", &[]),
        &chosen(&order),
        &NoToken,
        &NoIsolate,
        &SigningSession::default(),
    )
    .expect_err("ese documento no se puede leer");

    assert_eq!(Failure::from(failure).situation, "documentUnreadable");
}

#[test]
fn the_postsign_stops_before_the_bridge_when_no_cycle_was_started() {
    let failure = finish(&NoIsolate, &SigningSession::default())
        .err()
        .expect("no hay ciclo abierto");

    assert_eq!(Failure::from(failure).situation, "unknown");
}

#[test]
fn the_pin_has_nothing_to_sign_when_no_cycle_was_started() {
    let failure = sign_on_token(
        &NoToken,
        &SigningSession::default(),
        &ProtectedSecret::from_str("1234"),
    )
    .expect_err("no hay ciclo abierto");

    assert_eq!(Failure::from(failure).situation, "unknown");
}

#[test]
fn cancelling_leaves_no_cycle_behind() {
    let session = SigningSession::default();

    cancel(&session);

    assert!(
        take_signed_cycle(&session).is_err(),
        "no queda ciclo que llevarse"
    );
}

/// Un token que firma sin pedir secreto y devuelve lo firmado marcado con su algoritmo.
struct ATokenThatMarksWhatItSigns;

impl crate::signing::ports::Signer for ATokenThatMarksWhatItSigns {
    fn secret_of(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
    ) -> Result<
        crate::identity::domain::secret::StoreSecret,
        crate::identity::domain::error::TokenError,
    > {
        Ok(crate::identity::domain::secret::StoreSecret::NotNeeded)
    }

    fn offers(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
        _algorithm: crate::identity::domain::algorithm::SignatureAlgorithm,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        algorithm: crate::identity::domain::algorithm::SignatureAlgorithm,
        data: &[u8],
    ) -> Result<Vec<u8>, crate::identity::domain::error::TokenError> {
        Ok([algorithm.name().as_bytes(), b" sobre ", data].concat())
    }

    fn accepts_the_secret(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        Ok(())
    }
}

#[test]
fn a_bare_pkcs1_for_the_site_is_the_token_signing_the_data_without_the_bridge() {
    use super::{begin_for_the_site, DeclaredByTheSite};
    use crate::identity::domain::algorithm::SignatureAlgorithm;
    use crate::signing::domain::bridge::SignatureOperation;

    let path = "/run/user/1000/sede/datos.bin";
    let files = DocumentsInMemory::default().with(path, b"los datos de la sede");
    let session = SigningSession::default();

    begin_for_the_site(
        &files,
        DocumentToSign {
            handle: "asa".to_owned(),
            document: Document::opened(path),
        },
        &a_certificate("FIRMA", &[]),
        DeclaredByTheSite {
            format: Format::Pkcs1,
            algorithm: SignatureAlgorithm::Sha512Rsa,
            operation: SignatureOperation::Sign,
            parameters: &std::collections::BTreeMap::new(),
            allow_unregistered_signatures: false,
        },
        &ATokenThatMarksWhatItSigns,
        &NoIsolate,
        &session,
    )
    .expect("NONE se prefirma sin el hilo del puente");
    sign_on_token(
        &ATokenThatMarksWhatItSigns,
        &session,
        &ProtectedSecret::from_str(""),
    )
    .expect("el token firma");
    let signed = finish(&NoIsolate, &session).expect("NONE se postfirma sin el hilo del puente");

    assert_eq!(
        signed.completed.signed_document(),
        b"SHA512withRSA sobre los datos de la sede"
    );
}

const A_HOLDER_WITH_AN_ID: &str = "ADA LOVELACE BYRON - 99999999R";
const THE_MASKED_HOLDER: &str = "ADA LOVELACE BYRON - ***9999**";

fn an_order_with(content: serde_json::Value, with_rubric: bool) -> SigningOrder {
    SigningOrder {
        content: serde_json::from_value(content).expect("el contenido es de la ventana"),
        with_rubric,
        rubric: Some("UNA-RUBRICA".to_owned()),
        ..an_order()
    }
}

fn config_of(order: &SigningOrder) -> SignatureConfig {
    let certificate = TestAuthority::root("AC FNMT Usuarios")
        .issues(A_HOLDER_WITH_AN_ID)
        .as_certificate("FIRMA");
    config_for(&chosen(order), &certificate).expect("cabe")
}

#[test]
fn the_complete_model_is_the_default_sentence_of_autofirma() {
    let config = config_of(&an_order_with(json!({ "model": "complete" }), false));

    assert_eq!(
        config.layer2_text,
        Some(format!(
            "Firmado por {THE_MASKED_HOLDER} el día 31/08/26, 12:00:00 con un certificado emitido por AC FNMT Usuarios"
        ))
    );
    assert_eq!(
        config.rubric_image, None,
        "sin «Con rúbrica» no va la imagen"
    );
}

#[test]
fn the_rubric_only_model_is_the_image_and_no_text() {
    let config = config_of(&an_order_with(json!({ "model": "rubricOnly" }), false));

    assert_eq!(config.layer2_text.as_deref(), Some(""));
    assert_eq!(config.rubric_image.as_deref(), Some("UNA-RUBRICA"));
}

#[test]
fn the_custom_model_substitutes_each_datum_and_masks_the_id_inside_the_signer() {
    let phrase = json!([
        { "text": "Conforme, " },
        { "datum": "signer" },
        { "text": " el " },
        { "datum": "signedAt" },
        { "text": " con " },
        { "datum": "issuer" },
    ]);

    let config = config_of(&an_order_with(
        json!({ "model": "custom", "phrase": phrase }),
        true,
    ));

    assert_eq!(
        config.layer2_text,
        Some(format!(
            "Conforme, {THE_MASKED_HOLDER} el 31/08/26, 12:00:00 con AC FNMT Usuarios"
        ))
    );
    assert_eq!(config.rubric_image.as_deref(), Some("UNA-RUBRICA"));
}

#[test]
fn a_placeholder_typed_into_the_phrase_does_not_reach_the_bridge() {
    let phrase = json!([{ "text": "$$SUBJECTCN$$ y $$$ISSUERCN$$$" }]);

    let config = config_of(&an_order_with(
        json!({ "model": "custom", "phrase": phrase }),
        false,
    ));

    let text = config.layer2_text.expect("la ventana compone el texto");
    assert!(!text.contains("$$"), "{text}");
}

#[test]
fn previous_signatures_in_does_not_reach_the_engine_for_a_document_that_is_not_there() {
    let files = DocumentsInMemory::default();
    let document = Document::opened("/tmp/no-existe.pdf");
    let engine = AnEngineThatReports::default();

    assert!(previous_signatures_in(&files, &engine, &document).is_err());
}

#[test]
fn the_signatures_of_the_signed_document_are_read_from_where_it_landed() {
    let session = SigningSession::default();
    note_delivered(
        &session,
        std::path::PathBuf::from("/tmp/contrato-firmado.pdf"),
    );
    let files = DocumentsInMemory::default().with("/tmp/contrato-firmado.pdf", b"%PDF-1.7 firmado");
    let engine = AnEngineThatReports::default();

    signed_document_signatures_in(&files, &engine, &session).expect("el motor contesta");

    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(engine.last_document_b64())
            .expect("es base64"),
        b"%PDF-1.7 firmado"
    );
}

#[test]
fn there_are_no_signatures_to_read_before_the_first_signature_of_the_session() {
    let session = SigningSession::default();
    let files = DocumentsInMemory::default();
    let engine = AnEngineThatReports::default();

    assert!(signed_document_signatures_in(&files, &engine, &session).is_err());
}

/// Un token que apunta el algoritmo que se le ofrece y que no admite que se le pida el secreto.
struct ATokenThatNotesTheAlgorithmOffered(std::sync::Mutex<Vec<SignatureAlgorithm>>);

impl crate::signing::ports::Signer for ATokenThatNotesTheAlgorithmOffered {
    fn secret_of(
        &self,
        _reference: &CertificateRef,
    ) -> Result<StoreSecret, crate::identity::domain::error::TokenError> {
        Ok(StoreSecret::NotNeeded)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        algorithm: SignatureAlgorithm,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        crate::lock(&self.0).push(algorithm);
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        _data: &[u8],
    ) -> Result<Vec<u8>, crate::identity::domain::error::TokenError> {
        unreachable!("abrir el ciclo no firma")
    }

    fn accepts_the_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        unreachable!("abrir el ciclo no prueba el secreto")
    }
}

fn begin_with(
    certificate: &TokenCertificate,
    token: &ATokenThatNotesTheAlgorithmOffered,
) -> Result<StoreSecret, CycleFailure> {
    let order = an_order();
    let files = DocumentsInMemory::default().with(&order.document, b"%PDF-1.7 contenido");
    let bridge = ABridgeThatSigns::default();
    begin(
        &files,
        DocumentToSign {
            handle: order.document.clone(),
            document: Document::opened(order.document.clone()),
        },
        certificate,
        &chosen(&order),
        token,
        &AnIsolateWith(&bridge),
        &SigningSession::default(),
    )
}

#[test]
fn only_the_incremental_signature_asks_the_bridge_to_write_after_the_original() {
    let order = an_order();
    let files = DocumentsInMemory::default().with(&order.document, b"%PDF-1.7 contenido");
    let bridge = ABridgeThatSigns::default();
    let token = ATokenThatNotesTheAlgorithmOffered(Default::default());
    let certificate = an_rsa_certificate("FIRMA");
    let document = || DocumentToSign {
        handle: order.document.clone(),
        document: Document::opened(order.document.clone()),
    };

    begin(
        &files,
        document(),
        &certificate,
        &chosen(&order),
        &token,
        &AnIsolateWith(&bridge),
        &SigningSession::default(),
    )
    .expect("el ciclo se abre");
    begin_as_incremental_revision(
        &files,
        document(),
        &certificate,
        &chosen(&order),
        &token,
        &AnIsolateWith(&bridge),
        &SigningSession::default(),
    )
    .expect("el ciclo se abre");

    let calls = bridge.calls();
    assert!(!calls[0].extra_params.contains("alwaysCreateRevision"));
    assert!(calls[1]
        .extra_params
        .contains("alwaysCreateRevision=true\n"));
}

#[test]
fn a_certificate_of_an_elliptic_curve_asks_the_token_for_sha256_ecdsa() {
    let token = ATokenThatNotesTheAlgorithmOffered(Default::default());

    begin_with(&a_usable_certificate("FIRMA"), &token).expect("el ciclo se abre");

    assert_eq!(*crate::lock(&token.0), [SignatureAlgorithm::Sha256Ecdsa]);
}

#[test]
fn a_certificate_of_an_rsa_key_asks_the_token_for_sha256_rsa() {
    let token = ATokenThatNotesTheAlgorithmOffered(Default::default());

    begin_with(&an_rsa_certificate("FIRMA"), &token).expect("el ciclo se abre");

    assert_eq!(*crate::lock(&token.0), [SignatureAlgorithm::Sha256Rsa]);
}

#[test]
fn a_key_that_is_neither_rsa_nor_elliptic_is_refused_before_the_token_is_asked() {
    let token = ATokenThatNotesTheAlgorithmOffered(Default::default());

    let failure = begin_with(&a_certificate("FIRMA", &[]), &token).expect_err("esa clave no firma");

    assert_eq!(Failure::from(failure).situation, "keyKindUnsupported");
    assert!(crate::lock(&token.0).is_empty());
}
