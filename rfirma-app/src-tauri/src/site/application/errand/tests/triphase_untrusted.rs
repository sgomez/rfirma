//! Pruebas de la firma contra un servidor trifásico que presenta un certificado TLS que el sistema no reconoce.

use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE;
use base64::Engine as _;

use super::support::*;
use super::support_requests::*;
use super::support_window::AWindow;
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::configuration_memory::Configuration;
use crate::signing::application::tests::a_memory;
use crate::site::application::errand::*;
use crate::site::application::startup::SiteWindow;
use crate::site::application::tests::{
    InMemoryBatchServices, InMemoryTriphaseServer, UNTRUSTED_SERVLET,
};
use crate::site::domain::channel::ArrivalMode;
use crate::site::domain::protocol::{AfirmaUrl, ChannelMessage, SafCode, WireAnswer};

const THE_SERVER: &str = "serverUrl=https://sede.example/tri";

const NOT_MANDATORY: &str = "mandatoryCertSelection=false\n";

fn a_cades_triphase(extra: &str) -> AfirmaUrl {
    let text = format!(
        "afirma://sign?op=sign&idsession={CREDENTIAL}&format=CAdEStri&algorithm=SHA256&dat={}{extra}",
        URL_SAFE.encode(b"los datos")
    );
    let ChannelMessage::Operation { url } = ChannelMessage::read(&text) else {
        panic!("una URL del protocolo es una operacion");
    };
    url
}

struct Finished {
    refused: ConsentError,
    shown: Option<Moment>,
    window: Vec<&'static str>,
    received_before_closing: Option<String>,
    received_after_closing: Option<String>,
}

/// Atiende la firma contra `server`, la consiente con su único certificado, la firma y cierra la ventana.
fn finished_against(server: InMemoryTriphaseServer, honoured: bool) -> Finished {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    memory
        .remember_configuration(&Configuration {
            honour_automatic_selection: honoured,
            ..Configuration::default()
        })
        .expect("la memoria de pruebas escribe");
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let live = a_live();
    assert!(live.begin(Errand::of(
        crate::site::domain::protocol::NegotiatedCredential::Required(a_credential()),
        ArrivalMode::Awaited,
        a_codec()
    )));
    let window = Arc::new(AWindow::default());
    live.keep_the_window(Arc::clone(&window) as Arc<dyn SiteWindow>);
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering(THE_SERVER);
    let neighbours = a_signer_for_the_batch(home.path(), &listed, &memory, &ours);
    let desk = ErrandDesk {
        triphase: Arc::new(server),
        ..a_desk_for_the_batch(
            &engine,
            &policies,
            &neighbours,
            home.path(),
            Arc::new(InMemoryBatchServices::default()),
        )
    };

    let extra = if honoured {
        format!("&properties={}", URL_SAFE.encode(NOT_MANDATORY))
    } else {
        String::new()
    };
    let url = a_cades_triphase(&extra);
    let ErrandStep::AskingToSign(asked) =
        remembered(&live, attend_operation(&desk, &url, decoded(&url), &live))
    else {
        panic!("una firma pide consentimiento");
    };
    assert_eq!(asked.without_asking, honoured, "{asked:?}");
    let chosen = asked
        .already_chosen
        .clone()
        .unwrap_or_else(|| asked.certificates[0].id.clone());
    consent(&desk, Choice::of(&chosen), &live).expect("el certificado sirve");
    let refused = finish_the_server_signature(&desk, &the_typed_secret(), &live)
        .expect_err("sin servidor de confianza no hay firma");
    let shown = live.moment();
    let received_before_closing = what_the_site_received(&mut wire);
    let shown_window = window.asked();
    answer_before_closing_within(&live, Duration::from_millis(50));
    Finished {
        refused,
        shown,
        window: shown_window,
        received_before_closing,
        received_after_closing: what_the_site_received(&mut wire),
    }
}

fn assert_shown_then_answered_with(finished: &Finished, code: SafCode) {
    assert!(matches!(finished.refused, ConsentError::Shown(_)));
    assert!(
        matches!(&finished.shown, Some(Moment::ShowingTheServiceRefusal(shown)) if shown.server() == UNTRUSTED_SERVLET),
        "{:?}",
        finished.shown
    );
    assert!(
        finished.window.contains(&"enseñada"),
        "{:?}",
        finished.window
    );
    assert_eq!(
        finished.received_before_closing, None,
        "hasta que se cierre la ventana"
    );
    assert_eq!(
        finished.received_after_closing,
        Some(WireAnswer::refused(code).on_the_wire())
    );
}

#[test]
fn a_triphase_server_with_an_untrusted_certificate_is_shown_and_the_site_gets_its_code_once_its_window_closes(
) {
    let finished = finished_against(InMemoryTriphaseServer::untrusted(), false);

    assert_shown_then_answered_with(&finished, SafCode::SignatureFailed);
}

#[test]
fn a_triphase_signature_with_the_certificate_chosen_on_its_own_still_shows_the_untrusted_server() {
    let finished = finished_against(InMemoryTriphaseServer::untrusted(), true);

    assert_shown_then_answered_with(&finished, SafCode::SignatureFailed);
}

#[test]
fn a_triphase_server_that_is_down_is_still_answered_at_once_without_showing_anything() {
    let finished = finished_against(InMemoryTriphaseServer::unreachable(), false);

    assert_eq!(
        finished.received_before_closing,
        Some(WireAnswer::refused(SafCode::SignatureFailed).on_the_wire())
    );
    assert!(
        !matches!(finished.shown, Some(Moment::ShowingTheServiceRefusal(_))),
        "{:?}",
        finished.shown
    );
    assert!(
        !finished.window.contains(&"enseñada"),
        "{:?}",
        finished.window
    );
}
