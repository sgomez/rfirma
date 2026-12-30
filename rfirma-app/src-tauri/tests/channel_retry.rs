//! La ventana de sede vuelve delante si la sede llama otra vez mientras espera a la persona (ADR-0020).

#[allow(unused_imports)]
#[path = "channel_client/support.rs"]
mod channel_support;
#[path = "channel_retry/support.rs"]
mod support;

use channel_support::*;
use support::*;

use rfirma_lib::site::adapters::scratch::RealScratch;
use rfirma_lib::site::application::errand::{download_one, Moment};

/// Lo que recibe la operación que llega con otra en vuelo (ADR-0024).
const BUSY: &str = "SAF_45: No se ha podido abrir el canal de comunicacion";

fn chooses_a_certificate(moment: &Moment) -> bool {
    matches!(moment, Moment::AskingForConsent { .. })
}

fn consents_to_sign(moment: &Moment) -> bool {
    matches!(moment, Moment::AskingToSign { .. })
}

fn saves_a_file(moment: &Moment) -> bool {
    matches!(moment, Moment::Saving { .. })
}

#[test]
fn a_retry_over_the_same_connection_brings_the_window_forward_before_the_answer() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut client = site.a_client();
    site.ask(
        &mut client,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );
    let before = site.steps();

    site.send(&mut client, &echo());
    site.until_raised(1);

    assert_eq!(site.steps(), [before, vec!["delante"]].concat());
    assert!(
        site.live
            .moment()
            .as_ref()
            .is_some_and(chooses_a_certificate),
        "la persona sigue donde estaba"
    );
}

#[test]
fn a_retry_over_another_connection_brings_the_window_forward_and_is_still_refused_as_busy() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    let refused = site.say(&mut second, &an_operation("selectcert"));

    assert_eq!(refused.as_deref(), Some(BUSY));
    assert_eq!(site.raised(), 1);
}

#[test]
fn a_relaunch_of_the_third_protocol_brings_forward_the_window_of_the_first_instance() {
    let a_launch = |idsession: &str| format!("afirma://websocket?v=3&idsession={idsession}");
    let site = ALaunch::of(&a_launch(CREDENTIAL), LONG, ADesk::default());
    let mut first = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    let mut relaunched = site.a_client();
    let greeted = site.say(&mut relaunched, "echo=-idsession=otroIntentoDeLaSede00@EOF");

    assert_eq!(greeted.as_deref(), Some("OK"));
    assert_eq!(site.raised(), 1);
}

#[test]
fn a_site_that_insists_brings_the_window_forward_once_per_interval() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    for _ in 0..3 {
        site.say(&mut second, &echo());
    }

    assert_eq!(site.raised(), 1);
}

#[test]
fn a_retry_past_the_interval_brings_the_window_forward_again() {
    let interval = Duration::from_millis(100);
    let site = ALaunch::raising_at_most_every(interval, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    site.say(&mut second, &echo());
    std::thread::sleep(interval);
    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 2);
}

#[test]
fn a_site_that_never_stops_insisting_does_not_put_off_the_next_time() {
    let interval = Duration::from_millis(500);
    let site = ALaunch::raising_at_most_every(interval, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    let started = std::time::Instant::now();
    while site.raised() < 2 {
        assert!(
            started.elapsed() < PATIENCE,
            "los reintentos callados han alargado el plazo"
        );
        site.say(&mut second, &echo());
        std::thread::sleep(interval / 10);
    }

    assert!(started.elapsed() >= interval);
}

#[test]
fn a_retry_that_does_not_bring_the_window_forward_spends_no_interval() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(&mut first, &a_save(), saves_a_file);
    site.say(&mut second, &echo());
    assert_eq!(
        site.raised(),
        0,
        "el diálogo de guardar es el que está delante"
    );
    site.decline();
    assert_eq!(site.hear(&mut first), "CANCEL");
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 1);
}

#[test]
fn a_retry_while_the_person_types_the_pin_leaves_the_windows_alone() {
    let (desk, waits_for_the_dialog, types) = ADesk::asking_for_the_pin();
    let site = ALaunch::raising_at_most_every(LONG, desk);
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &a_signature("CAdES", b"datos"),
        consents_to_sign,
    );

    std::thread::scope(|scope| {
        scope.spawn(|| site.consent());
        waits_for_the_dialog
            .recv_timeout(PATIENCE)
            .expect("se abre el PIN");
        site.say(&mut second, &echo());
        types.send(()).expect("se teclea el PIN");
    });
    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 0);
}

#[test]
fn after_a_consented_operation_the_next_one_can_be_brought_forward() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );
    site.consent();
    site.hear(&mut first);
    site.ask(
        &mut first,
        &a_signature("CAdES", b"datos"),
        consents_to_sign,
    );

    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 1);
}

#[test]
fn a_retry_brings_the_window_forward_while_the_person_has_to_confirm() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::asking_to_confirm());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(&mut first, &a_signature("CAdES", b"datos"), |moment| {
        matches!(moment, Moment::AskingToConfirm { .. })
    });

    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 1);
}

#[test]
fn a_retry_brings_the_window_forward_while_the_person_marks_the_area() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::asking_for_the_area());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(&mut first, &a_signature("PAdES", b"%PDF-1.7\n"), |moment| {
        matches!(moment, Moment::MarkingTheArea { .. })
    });

    site.say(&mut second, &echo());

    assert_eq!(site.raised(), 1);
}

#[test]
fn a_retry_with_the_dialog_of_a_download_open_does_not_cover_it() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &a_signature("CAdES", b"datos"),
        consents_to_sign,
    );

    download_one(
        &site.live,
        "documento",
        &|_| Ok(b"datos".to_vec()),
        |_| {
            site.say(&mut second, &echo());
            Ok(None)
        },
        &RealScratch,
    )
    .expect("la persona cierra el diálogo");
    assert_eq!(site.raised(), 0);

    site.say(&mut second, &echo());
    assert_eq!(site.raised(), 1, "cerrado el diálogo, vuelve a esperar");
}

#[test]
fn messages_without_an_operation_in_flight_do_not_bring_the_window_forward() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut client = site.a_client();

    site.say(&mut client, &echo());
    site.ask(
        &mut client,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );
    site.decline();
    site.hear(&mut client);
    site.say(&mut client, &echo());

    assert_eq!(site.raised(), 0);
}

#[test]
fn a_message_with_another_credential_does_not_bring_the_window_forward() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut first = site.a_client();
    let mut second = site.a_client();
    site.ask(
        &mut first,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );

    let refused = site
        .say(&mut second, "echo=-idsession=otraPaginaDelEquipo0@EOF")
        .expect("el canal contesta");

    assert!(refused.starts_with("SAF_46"), "{refused}");
    assert_eq!(site.raised(), 0);
}

#[test]
fn retries_over_the_same_connection_are_answered_in_order_once_the_first_is() {
    let site = ALaunch::raising_at_most_every(LONG, ADesk::default());
    let mut client = site.a_client();
    site.ask(
        &mut client,
        &an_operation("selectcert"),
        chooses_a_certificate,
    );
    site.send(&mut client, &echo());
    site.send(&mut client, &a_save());
    site.until_raised(1);
    assert!(
        site.wait(client.is_still_open()),
        "nada se contesta antes que la primera"
    );

    site.decline();

    assert_eq!(site.hear(&mut client), "CANCEL");
    assert_eq!(site.hear(&mut client), "OK");
    site.until_asked(saves_a_file);
    site.decline();
    assert_eq!(site.hear(&mut client), "CANCEL");
}
