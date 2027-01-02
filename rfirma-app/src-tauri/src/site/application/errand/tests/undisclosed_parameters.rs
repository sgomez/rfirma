//! Pruebas de que lo que declara la sede, contraseñas incluidas, no sale en el `Debug` de ningún paso del trámite.

use super::support::*;
use super::support_requests::*;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::tests::a_memory;
use crate::site::application::errand::*;
use crate::site::domain::protocol::{AfirmaUrl, ChannelMessage, SignatureRound};
use crate::site::domain::triphase_server::{ServerCall, ServerFormat};
use base64::Engine as _;

const PROPERTIES: &str = "tsaURL=https://tsa.example\ntsaPwd=la-de-tsaPwd\n";

fn a_request(parameters: &str) -> AfirmaUrl {
    let text = format!(
        "afirma://request?idsession={CREDENTIAL}&algorithm=SHA256withRSA&properties={}&{parameters}",
        base64::engine::general_purpose::URL_SAFE.encode(PROPERTIES)
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&text) else {
        panic!("una URL del protocolo es una operacion");
    };
    url
}

fn a_batch_declaring_the_password() -> AfirmaUrl {
    let batch = format!(
        "{{\"algorithm\":\"SHA256\",\"format\":\"CAdES\",\"extraparams\":\"{}\",\
         \"singlesigns\":[{{\"id\":\"001\",\"datareference\":\"{}\"}}]}}",
        in_the_batch(PROPERTIES.as_bytes()),
        in_the_batch(A_LOCAL_BINARY)
    );
    a_request(&format!(
        "op=batch&jsonbatch=true&localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(batch)
    ))
}

/// El paso en que queda esa petición, con la clave declarada también entre las expandidas.
fn the_step_of(url: &AfirmaUrl) -> ErrandStep {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let engine = AnEngine::answering(&[&[0]]);
    let policies = APolicyEngine::answering(PROPERTIES);
    let scratch = home.path().join("errand");
    let mut neighbours = a_neighbourhood(home.path(), &listed, &opened, &memory);
    neighbours.ours = ours;
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    attend_operation(&desk, url, decoded(url), &a_live())
}

#[test]
fn what_the_site_declares_stays_out_of_the_debug_of_every_request_and_step() {
    let encode = base64::engine::general_purpose::URL_SAFE;
    let pdf = encode.encode(A_PDF);
    let certified = encode.encode(b"%PDF-1.7\n/TransformMethod/DocMDP");
    let encoded_password = base64::engine::general_purpose::STANDARD.encode(PROPERTIES);

    for (url, what) in [
        (
            a_request(&format!("op=sign&format=PAdES&dat={pdf}")),
            "AskingToSign",
        ),
        (
            a_request(&format!("op=sign&format=PAdES&dat={certified}")),
            "AskingToConfirm",
        ),
        (a_request("op=sign&format=PAdES"), "PendingSignRequest"),
        (
            a_request("op=signandsave&cop=sign&format=PAdES"),
            "SignAndSaveRequest",
        ),
        (a_batch_declaring_the_password(), "LocalSingleSign"),
    ] {
        let shown = format!("{url:?} {:?} {:?}", decoded(&url), the_step_of(&url));

        assert!(shown.contains(what), "{what}: {shown}");
        for secret in ["la-de-tsaPwd", encoded_password.trim_end_matches('=')] {
            assert!(!shown.contains(secret), "{what} enseña «{secret}»: {shown}");
        }
    }
}

#[test]
fn what_the_site_declares_stays_out_of_the_debug_of_the_call_to_its_server() {
    let call = ServerCall {
        format: ServerFormat::Cades,
        round: SignatureRound::First,
        algorithm: "SHA256withRSA",
        certificate: b"el certificado",
        document: b"los datos",
        params: Some(PROPERTIES.into()),
    };

    let shown = format!("{call:?}");

    assert!(shown.contains("ServerCall"), "{shown}");
    assert!(!shown.contains("la-de-tsaPwd"), "{shown}");
}
