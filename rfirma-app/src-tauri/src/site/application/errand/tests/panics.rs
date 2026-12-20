//! Pruebas de un pánico a mitad del trámite: la sede recibe el código de la fase, y la ventana, el fallo interno.

use super::support::*;
use super::support_requests::a_signature;
use crate::crossing::Failure;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::tests::a_memory;
use crate::site::adapters::panic::unless_it_panics;
use crate::site::application::errand::*;
use crate::site::domain::channel::ArrivalMode;
use crate::site::domain::protocol::{
    AfirmaUrl, ChannelMessage, NegotiatedCredential, SafCode, WireAnswer,
};

/// Lo que recibe la sede y lo que recibe la ventana cuando la orden entra en pánico con el trámite en `url`.
fn a_panic_while_attending(url: AfirmaUrl) -> (Option<String>, Result<(), Failure>, LiveErrand) {
    a_panic_while_attending_with(url, &[0])
}

/// Lo mismo, con el filtro de la sede dejando pasar solo los certificados `passing`.
fn a_panic_while_attending_with(
    url: AfirmaUrl,
    passing: &[usize],
) -> (Option<String>, Result<(), Failure>, LiveErrand) {
    let home = tempfile::tempdir().expect("hay directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let engine = AnEngine::answering(&[passing]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours = a_neighbourhood(home.path(), &listed, &opened, &memory);
    neighbours.ours = ours;
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let live = a_live();
    assert!(live.begin(Errand::of(
        NegotiatedCredential::Required(a_credential()),
        ArrivalMode::Awaited,
        a_codec()
    )));
    let (reply, mut wire) = the_wire();
    let step = attend(&desk, url, reply, &live).expect("hay codec");
    assert!(
        step.moment().is_some(),
        "el tramite espera a la persona: {step:?}"
    );

    let refused = unless_it_panics(&live, || -> Result<(), Failure> {
        panic!("no se lee /home/persona/contrato.pdf")
    });

    (what_the_site_received(&mut wire), refused, live)
}

fn an_operation_of(text: &str) -> AfirmaUrl {
    let ChannelMessage::Operation { url } = ChannelMessage::read(text) else {
        panic!("una URL del protocolo es una operacion");
    };
    url
}

#[test]
fn a_panic_while_signing_closes_the_errand_with_the_code_of_a_failed_signature() {
    let (received, refused, live) = a_panic_while_attending(a_signature("sign", ""));

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::SignatureFailed).on_the_wire())
    );
    assert_eq!(
        refused.map_err(|failure| failure.situation),
        Err("internalFailure".to_owned()),
        "la ventana recibe el fallo interno y cierra con un desenlace de fallo"
    );
    assert!(live.current().is_none(), "el tramite queda cerrado");
}

#[test]
fn a_panic_while_choosing_the_identity_answers_that_the_keystore_could_not_be_reached() {
    let (received, _, _) = a_panic_while_attending(an_operation(""));

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::CannotAccessKeystore).on_the_wire())
    );
}

#[test]
fn a_panic_while_saving_answers_that_the_data_could_not_be_saved() {
    let (received, _, _) = a_panic_while_attending(an_operation_of(&format!(
        "afirma://save?op=save&idsession={CREDENTIAL}&dat=SG9sYQ=="
    )));

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::CannotSaveData).on_the_wire())
    );
}

#[test]
fn a_panic_while_loading_answers_that_the_data_could_not_be_loaded() {
    let (received, _, _) = a_panic_while_attending(an_operation_of(&format!(
        "afirma://load?op=load&idsession={CREDENTIAL}"
    )));

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::CannotLoadData).on_the_wire())
    );
}

#[test]
fn a_panic_with_no_errand_waiting_answers_nobody_and_still_refuses_the_call() {
    let live = a_live();
    let (reply, mut wire) = the_wire();
    live.answer_through(reply);

    let refused = unless_it_panics(&live, || -> Result<(), Failure> { panic!("sin tramite") });

    assert_eq!(what_the_site_received(&mut wire), None);
    assert_eq!(
        refused.map_err(|failure| failure.situation),
        Err("internalFailure".to_owned())
    );
}

#[test]
fn a_panic_with_no_certificate_the_site_accepts_closes_the_errand_with_the_code_of_its_operation() {
    let (received, _, live) = a_panic_while_attending_with(an_operation(""), &[]);

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::CannotAccessKeystore).on_the_wire())
    );
    assert!(live.current().is_none(), "el tramite queda cerrado");
}

#[test]
fn a_panic_with_no_certificate_for_a_local_batch_answers_the_code_of_a_local_batch() {
    let (received, _, _) = a_panic_while_attending_with(
        an_operation_of(&format!(
            "afirma://batch?op=batch&idsession={CREDENTIAL}&localBatchProcess=true&jsonbatch=true&dat=e30="
        )),
        &[],
    );

    assert_eq!(
        received,
        Some(WireAnswer::refused(SafCode::LocalBatchSign).on_the_wire())
    );
}
