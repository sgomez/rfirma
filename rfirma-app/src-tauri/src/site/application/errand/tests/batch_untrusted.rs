//! Pruebas del lote remoto cuyos servlets presentan un certificado TLS que el sistema no reconoce.

use std::sync::Arc;
use std::time::Duration;

use super::support::*;
use super::support_requests::*;
use super::support_window::{attended_on_a_bare_desk, AWindow};
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::configuration_memory::Configuration;
use crate::signing::application::tests::a_memory;
use crate::site::adapters::frontier;
use crate::site::application::errand::*;
use crate::site::application::startup::SiteWindow;
use crate::site::application::tests::{InMemoryBatchServices, UNTRUSTED_SERVLET};
use crate::site::domain::channel::{ArrivalMode, ChannelTenure};
use crate::site::domain::protocol::{
    AfirmaUrl, ChannelMessage, NegotiatedCredential, SafCode, WireAnswer,
};
use base64::Engine as _;

const A_JSON_LOTE: &str = "{\"algorithm\":\"SHA256\",\"stoponerror\":false,\"singlesigns\":[{\"id\":\"001\",\"datareference\":\"AAAA\"}]}";

const A_PRESIGN: &[u8] =
    b"{\"td\":{\"format\":\"PAdES\",\"signinfo\":[{\"id\":\"001\",\"params\":{\"PRE\":\"QUJD\"}}]}}";

const NOT_MANDATORY: &str = "mandatoryCertSelection=false\n";

fn a_batch_declaring(declared: &str) -> AfirmaUrl {
    let engine = base64::engine::general_purpose::URL_SAFE;
    let text = format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&\
         batchpresignerurl=https%3A%2F%2Fpresigner.example%2Fpre&\
         batchpostsignerurl=https%3A%2F%2Fpostsigner.example%2Fpost&dat={}&properties={}",
        engine.encode(A_JSON_LOTE),
        engine.encode(declared)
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

/// Atiende el lote contra `services`, lo consiente con su único certificado, lo firma y cierra la ventana.
fn finished_against(services: InMemoryBatchServices, declared: &str, honoured: bool) -> Finished {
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
        NegotiatedCredential::Required(a_credential()),
        ArrivalMode::Awaited,
        a_codec()
    )));
    let window = Arc::new(AWindow::default());
    live.keep_the_window(Arc::clone(&window) as Arc<dyn SiteWindow>);
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let neighbours = a_signer_for_the_batch(home.path(), &listed, &memory, &ours);
    let desk = a_desk_for_the_batch(
        &engine,
        &policies,
        &neighbours,
        home.path(),
        Arc::new(services),
    );

    let url = a_batch_declaring(declared);
    let ErrandStep::AskingToSignTheBatch(asked) =
        remembered(&live, attend_operation(&desk, &url, decoded(&url), &live))
    else {
        panic!("un lote pide consentimiento");
    };
    assert_eq!(asked.without_asking, honoured, "{asked:?}");
    let chosen = asked
        .already_chosen
        .clone()
        .unwrap_or_else(|| asked.certificates[0].id.clone());
    consent(&desk, Choice::of(&chosen), &live).expect("el certificado sirve");
    let refused = finish_the_batch(&desk, &the_typed_secret(), &live)
        .expect_err("sin servlet de confianza no hay lote");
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
fn a_batch_whose_presigner_is_untrusted_is_shown_and_the_site_gets_saf_26_once_its_window_closes() {
    let finished = finished_against(InMemoryBatchServices::untrusted_in_presign(), "", false);

    assert!(matches!(finished.refused, ConsentError::Shown(_)));
    assert_shown_then_answered_with(&finished, SafCode::ContactBatchService);
}

#[test]
fn a_batch_whose_postsigner_is_untrusted_is_shown_and_answered_only_once_its_window_closes() {
    let finished = finished_against(
        InMemoryBatchServices::untrusted_in_postsign(A_PRESIGN.to_vec()),
        "",
        false,
    );

    assert_shown_then_answered_with(&finished, SafCode::ContactBatchService);
}

#[test]
fn a_batch_signed_with_the_certificate_chosen_on_its_own_still_shows_the_untrusted_presigner() {
    let finished = finished_against(
        InMemoryBatchServices::untrusted_in_presign(),
        NOT_MANDATORY,
        true,
    );

    assert_shown_then_answered_with(&finished, SafCode::ContactBatchService);
}

#[test]
fn a_batch_whose_presigner_is_down_is_still_answered_at_once_without_showing_anything() {
    let finished = finished_against(InMemoryBatchServices::unreachable(), "", false);

    assert_eq!(
        finished.received_before_closing,
        Some(WireAnswer::refused(SafCode::ContactBatchService).on_the_wire())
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

/// Atiende el lote por un WebSocket que sigue sirviendo, lo deja colgado en la postfirma, hace `meanwhile` y lo suelta para que falle por certificado.
fn failing_late_while(
    live: &LiveErrand,
    window: &Arc<AWindow>,
    meanwhile: impl FnOnce() + Send,
) -> Result<(), ConsentError> {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    assert!(live.begin(
        Errand::of(
            NegotiatedCredential::Required(a_credential()),
            ArrivalMode::Awaited,
            a_codec()
        )
        .with_tenure(ChannelTenure::WhileTheFirstClientStays)
    ));
    live.keep_the_window(Arc::clone(window) as Arc<dyn SiteWindow>);
    live.browser_arrived();
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let (services, hang) =
        InMemoryBatchServices::hanging_then_untrusted_in_postsign(A_PRESIGN.to_vec());
    let neighbours = a_signer_for_the_batch(home.path(), &listed, &memory, &ours);
    let desk = a_desk_for_the_batch(
        &engine,
        &policies,
        &neighbours,
        home.path(),
        Arc::new(services),
    );
    let url = a_batch_declaring("");
    let ErrandStep::AskingToSignTheBatch(asked) =
        remembered(live, attend_operation(&desk, &url, decoded(&url), live))
    else {
        panic!("un lote pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), live).expect("el certificado sirve");

    std::thread::scope(|scope| {
        let releasing = scope.spawn(move || {
            hang.reached
                .recv_timeout(Duration::from_secs(10))
                .expect("la postfirma debe llegar a colgarse");
            meanwhile();
            hang.release
                .send(())
                .expect("el hilo colgado sigue esperando");
        });
        let finished = finish_the_batch(&desk, &the_typed_secret(), live);
        releasing.join().expect("el hilo no debe entrar en panico");
        finished
    })
}

#[test]
fn a_batch_that_fails_by_certificate_after_its_window_closed_shows_nothing_more() {
    let window = Arc::new(AWindow::default());
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let seen_when_closed = std::sync::Mutex::new(Vec::new());

    let finished = failing_late_while(&live, &window, || {
        answer_before_closing_within(&live, Duration::from_millis(50));
        *seen_when_closed.lock().expect("sin envenenar") = window.asked();
    });

    assert_eq!(
        what_the_site_received(&mut wire),
        Some(frontier::cancelled().on_the_wire())
    );
    assert!(
        matches!(finished, Err(ConsentError::Declined)),
        "{finished:?}"
    );
    assert_eq!(
        window.asked(),
        *seen_when_closed.lock().expect("sin envenenar"),
        "la ventana ya contestada no se vuelve a enseñar"
    );
    assert!(
        !matches!(live.moment(), Some(Moment::ShowingTheServiceRefusal(_))),
        "{:?}",
        live.moment()
    );
}

#[test]
fn a_batch_that_fails_by_certificate_after_the_next_operation_arrived_leaves_it_alone() {
    let window = Arc::new(AWindow::default());
    let live = a_live();
    let (handle, _wire) = the_wire();
    live.answer_through(handle);
    let (next_handle, mut next_wire) = the_wire();

    let _ = failing_late_while(&live, &window, || {
        answer_before_closing_within(&live, Duration::from_millis(50));
        attended_on_a_bare_desk(an_operation(""), next_handle, &live);
    });

    assert!(
        !matches!(live.moment(), Some(Moment::ShowingTheServiceRefusal(_))),
        "{:?}",
        live.moment()
    );
    answer_before_closing_within(&live, Duration::from_millis(50));
    assert_ne!(
        what_the_site_received(&mut next_wire),
        Some(WireAnswer::refused(SafCode::ContactBatchService).on_the_wire()),
        "la operación siguiente no recibe el rechazo del lote"
    );
}
