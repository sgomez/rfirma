//! Pruebas del lote local de sede.

use std::sync::Arc;

use super::support::*;
use super::support_requests::*;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::tests::a_memory;
use crate::signing::domain::bridge::{Format, XadesVariant};
use crate::site::adapters::frontier;
use crate::site::application::errand::*;
use crate::site::application::tests::InMemoryBatchServices;
use crate::site::domain::protocol::{AfirmaUrl, ChannelMessage, DocumentType, SignatureRound};
use base64::Engine as _;

/// Un lote local de tres elementos donde el segundo pide un formato que el puente no atiende
/// (`cades-asic-s`), para ejercitar el fallo de un elemento sin depender del puente doblado.
fn a_local_batch_with_a_failing_second_item(stop_on_error: bool) -> AfirmaUrl {
    let lote = format!(
        "{{\"algorithm\":\"SHA256\",\"format\":\"auto\",\"stoponerror\":{},\"singlesigns\":[\
         {{\"id\":\"001\",\"datareference\":\"{}\"}},\
         {{\"id\":\"002\",\"datareference\":\"{}\",\"format\":\"pades\"}},\
         {{\"id\":\"003\",\"datareference\":\"{}\"}}]}}",
        stop_on_error,
        in_the_batch(A_LOCAL_PDF),
        in_the_batch(A_LOCAL_BINARY),
        in_the_batch(A_LOCAL_XML),
    );
    let text = format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&\
         localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(&lote)
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&text) else {
        panic!("una URL del protocolo es una operacion");
    };
    url
}

#[test]
fn a_local_batch_reaches_the_consent_with_a_summary_of_every_item() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours =
        neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    neighbours.signer = ATokenThatSigns::answering_in_ecdsa_der();
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch("");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };

    assert_eq!(
        asked.items.len(),
        3,
        "el momento dice que el lote lleva tres"
    );
    assert_eq!(asked.items[0].id, "001");
    assert_eq!(
        asked.items[0].format,
        Format::Pades,
        "la cabecera es un PDF"
    );
    assert_eq!(asked.items[0].round, SignatureRound::First);
    assert_eq!(asked.items[1].id, "002");
    assert_eq!(asked.items[1].format, Format::Cades, "ni PDF ni XML");
    assert_eq!(asked.items[1].round, SignatureRound::Again);
    assert_eq!(asked.items[2].id, "003");
    assert!(matches!(asked.items[2].format, Format::Xades(_)));
    assert_eq!(asked.already_chosen, None, "sin 'sticky' no hay elegido");
    assert_eq!(
        what_the_site_received(&mut wire),
        None,
        "el consentimiento del lote local no escribe nada en el cable"
    );

    let consented =
        consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");
    assert!(matches!(consented, Consented::SigningWith(_)));

    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    assert_eq!(
        neighbours.token.secrets_asked(),
        1,
        "el secreto se pide una sola vez para las tres firmas"
    );
    assert_eq!(
        neighbours.bridge.formats_of_the_presigns(),
        [
            Format::Pades,
            Format::Cades,
            Format::Xades(XadesVariant::Enveloping)
        ]
        .into_iter()
        .filter(|format| !format.signed_with_rades())
        .collect::<Vec<_>>(),
        "cada elemento cruza al puente con su propio formato, salvo el que firma rades"
    );
    let result = the_batch_result(&mut wire);
    assert_eq!(result.matches("\"result\":\"DONE_AND_SAVED\"").count(), 3);
    assert!(result.contains("\"id\":\"001\""));
    assert!(result.contains("\"id\":\"002\""));
    assert!(result.contains("\"id\":\"003\""));
    assert!(live.current().is_none());
    assert!(
        std::fs::read_dir(&scratch)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(true),
        "el trámite borra el documento de paso de cada elemento al cerrarse"
    );
}

#[test]
fn every_item_of_a_local_batch_reaches_the_consent_as_a_passing_document_with_its_handle() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch("");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };

    let expected = [
        ("001", A_LOCAL_PDF, DocumentType::Pdf),
        ("002", A_LOCAL_SIGNATURE, DocumentType::Unknown),
        ("003", A_LOCAL_XML, DocumentType::Xml),
    ];
    for (item, (id, bytes, detected)) in asked.items.iter().zip(expected) {
        assert_eq!(
            item.document.name.as_deref(),
            Some(id),
            "el nombre es el del lote"
        );
        assert_eq!(item.document.detected, detected, "{id}");
        assert_eq!(
            item.document.sha256,
            hex_of(&openssl::sha::sha256(bytes)),
            "{id}"
        );
        assert_eq!(
            crate::documents::application::documents::bytes_of(
                &crate::documents::adapters::files::RealFiles,
                &opened,
                &item.document.handle,
            )
            .expect("el asa del elemento se lee como la de cualquier documento"),
            bytes,
            "{id}"
        );
    }
}

#[test]
fn signing_the_local_batch_signs_the_documents_of_the_consent_without_writing_them_again() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours =
        neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    neighbours.signer = ATokenThatSigns::answering_in_ecdsa_der();
    let mut desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let writes = Arc::new(CountingScratch::default());
    desk.scratch = writes.clone();

    let url = a_local_batch("");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    assert_eq!(writes.count(), 3, "el consentimiento escribe cada elemento");
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");

    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    assert_eq!(
        writes.count(),
        3,
        "firmar no vuelve a escribir ningún elemento"
    );
    assert_eq!(
        the_batch_result(&mut wire)
            .matches("\"result\":\"DONE_AND_SAVED\"")
            .count(),
        3
    );
}

#[derive(Default)]
struct CountingScratch {
    writes: std::sync::atomic::AtomicUsize,
}

impl CountingScratch {
    fn count(&self) -> usize {
        self.writes.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl crate::site::ports::Scratch for CountingScratch {
    fn make_the_folder(&self, folder: &std::path::Path) -> Result<(), String> {
        crate::site::adapters::scratch::RealScratch.make_the_folder(folder)
    }

    fn write(&self, path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
        self.writes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        crate::site::adapters::scratch::RealScratch.write(path, bytes)
    }

    fn read(&self, path: &std::path::Path) -> Result<Vec<u8>, String> {
        crate::site::adapters::scratch::RealScratch.read(path)
    }

    fn erase(&self, path: &std::path::Path) {
        crate::site::adapters::scratch::RealScratch.erase(path);
    }
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn a_local_batch_that_stops_on_error_skips_what_came_before_and_after() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch_with_a_failing_second_item(true);
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");

    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    let result = the_batch_result(&mut wire);
    assert!(
        result.contains("\"id\":\"001\",\"result\":\"SKIPPED\""),
        "{result}"
    );
    assert!(
        result.contains("\"id\":\"002\",\"result\":\"ERROR_PRE\""),
        "{result}"
    );
    assert!(
        result.contains("\"id\":\"003\",\"result\":\"SKIPPED\""),
        "{result}"
    );
}

#[test]
fn a_local_batch_without_stoponerror_signs_around_the_failure() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch_with_a_failing_second_item(false);
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");

    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    let result = the_batch_result(&mut wire);
    assert!(
        result.contains("\"id\":\"001\",\"result\":\"DONE_AND_SAVED\""),
        "{result}"
    );
    assert!(
        result.contains("\"id\":\"002\",\"result\":\"ERROR_PRE\""),
        "{result}"
    );
    assert!(
        result.contains("\"id\":\"003\",\"result\":\"DONE_AND_SAVED\""),
        "{result}"
    );
}

#[test]
fn a_card_failure_in_a_local_batch_without_stoponerror_fails_the_whole_batch_with_its_code() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours =
        neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    neighbours.signer = ATokenThatSigns::locked_after(1);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch("");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");

    let refused = finish_the_local_batch(&desk, &the_typed_secret(), &live);

    assert!(matches!(refused, Err(ConsentError::Refused(_))));
    let answered = what_the_site_received(&mut wire).expect("la sede recibe el rechazo");
    assert!(answered.starts_with("SAF_52"), "{answered}");
    assert_eq!(
        neighbours.signer.attempts(),
        2,
        "el tercer documento no llega a la tarjeta"
    );
}

#[test]
fn a_local_batch_with_needcert_answers_the_signer() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_local_batch("&needcert=true");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");

    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    let answered = what_the_site_received(&mut wire).expect("la sede recibe el resultado del lote");
    let (result, signer) = answered
        .split_once('|')
        .expect("needcert añade el DER tras el resultado, separado por '|'");
    assert_eq!(
        signer,
        base64::engine::general_purpose::STANDARD.encode(ours[0].der())
    );
    assert!(!result.is_empty());
}

#[test]
fn a_sticky_local_batch_leaves_the_certificate_stuck_in_its_session_already_chosen_in_the_step() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let live = a_live();
    live.stick(ours[0].reference());
    let engine = AnEngine::answering(&[&[0]]);
    let policies = APolicyEngine::answering("");
    let neighbours = a_signer_for_the_batch(home.path(), &listed, &memory, &ours);
    let desk = a_desk_for_the_batch(
        &engine,
        &policies,
        &neighbours,
        home.path(),
        Arc::new(InMemoryBatchServices::default()),
    );

    let url = a_local_batch("&sticky=true");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = step else {
        panic!("un lote local pega el certificado, no lo contesta");
    };

    assert_eq!(
        asked.already_chosen.as_deref(),
        Some(asked.certificates[0].id.as_str()),
        "'sticky' resuelve el certificado sin preguntar"
    );
    assert!(asked.certificates[0].stuck);
}

#[test]
fn a_local_batch_that_is_declined_ends_in_a_cancel() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0]]);
    let policies = APolicyEngine::answering("");
    let neighbours = a_signer_for_the_batch(home.path(), &listed, &memory, &ours);
    let desk = a_desk_for_the_batch(
        &engine,
        &policies,
        &neighbours,
        home.path(),
        Arc::new(InMemoryBatchServices::default()),
    );

    let url = a_local_batch("");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    remembered(&live, step);

    decline(&live);

    assert_eq!(
        what_the_site_received(&mut wire),
        Some(frontier::cancelled().on_the_wire())
    );
}

#[test]
fn a_local_batch_in_format_none_returns_the_bare_pkcs1_of_each_item() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let lote = format!(
        "{{\"algorithm\":\"SHA256\",\"format\":\"NONE\",\"singlesigns\":[\
         {{\"id\":\"001\",\"datareference\":\"{}\"}}]}}",
        in_the_batch(A_LOCAL_BINARY),
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&\
         localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(&lote)
    )) else {
        panic!("una URL del protocolo es una operacion");
    };

    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local en NONE pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");
    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");

    let result = the_batch_result(&mut wire);
    assert!(
        result.contains(&format!(
            "\"id\":\"001\",\"result\":\"DONE_AND_SAVED\",\"signature\":\"{}\"",
            base64::engine::general_purpose::STANDARD.encode([0x01; 256])
        )),
        "el PKCS#1 del token, sin nada alrededor: {result}"
    );
}

#[test]
fn a_local_batch_without_format_is_refused_with_saf_20_only_after_the_consent() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let lote = format!(
        "{{\"algorithm\":\"SHA256\",\"singlesigns\":[{{\"id\":\"001\",\"datareference\":\"{}\"}}]}}",
        in_the_batch(A_LOCAL_PDF),
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&\
         localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(&lote)
    )) else {
        panic!("una URL del protocolo es una operacion");
    };

    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("el lote local se lee al firmarlo, no antes de elegir certificado");
    };
    assert_eq!(what_the_site_received(&mut wire), None);

    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");
    let refused = finish_the_local_batch(&desk, &the_typed_secret(), &live);

    assert!(matches!(refused, Err(ConsentError::Refused(_))));
    let answered = what_the_site_received(&mut wire).expect("la sede recibe el rechazo");
    assert!(answered.starts_with("SAF_20"), "{answered}");
}

#[test]
fn a_local_batch_without_algorithm_is_refused_with_saf_20_only_after_the_consent() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let neighbours = neighbours_for_the_local_batch(home.path(), &listed, &opened, &memory, &ours);
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let lote = format!(
        "{{\"format\":\"CAdES\",\"singlesigns\":[{{\"id\":\"001\",\"datareference\":\"{}\"}}]}}",
        in_the_batch(A_LOCAL_BINARY),
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&\
         localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(&lote)
    )) else {
        panic!("una URL del protocolo es una operacion");
    };

    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("el algoritmo del lote local se lee al firmarlo, no antes de elegir certificado");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");
    let refused = finish_the_local_batch(&desk, &the_typed_secret(), &live);

    assert!(matches!(refused, Err(ConsentError::Refused(_))));
    let answered = what_the_site_received(&mut wire).expect("la sede recibe el rechazo");
    assert!(answered.starts_with("SAF_20"), "{answered}");
}
