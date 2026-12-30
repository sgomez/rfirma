//! La causa probable que publica el trámite de sede cuando no llega la petición, con un cliente que se porta como cada navegador (ADR-0005, ADR-0036).

use crate::support::channel::*;
use crate::support::site::*;

use std::io::{Read as _, Write as _};
use std::net::{Shutdown, TcpStream};

use openssl::ssl::{SslConnector, SslMethod, SslStream, SslVerifyMode, SslVersion};
use openssl::x509::store::X509StoreBuilder;
use openssl::x509::{X509VerifyResult, X509};
use rfirma_lib::site::application::errand::Moment;
use rfirma_lib::site::application::startup::LocalCaReach;
use rfirma_lib::site::domain::connection_signs::ProbableCause;

const FIREFOX: Option<ProbableCause> = Some(ProbableCause::FirefoxPermission);
const LOCAL_CA: Option<ProbableCause> = Some(ProbableCause::LocalCaNotRecognised);
const CHROMIUM_PROMPT_PENDING: Option<ProbableCause> = Some(ProbableCause::ChromiumPermission {
    prompt_pending: true,
});
const CHROMIUM_PROMPT_CLOSED: Option<ProbableCause> = Some(ProbableCause::ChromiumPermission {
    prompt_pending: false,
});

/// Holgura para que los navegadores de cada prueba acaben antes de que venza el reloj.
const TIME_FOR_THE_BROWSERS: Duration = Duration::from_millis(1500);

#[test]
fn a_connection_closed_without_a_byte_points_to_the_firefox_permission() {
    let site = a_waiting_site();

    drop(site.a_connection());

    assert_eq!(site.gives_up_with(), FIREFOX);
}

#[test]
fn a_connection_reset_without_a_byte_points_to_the_firefox_permission() {
    let site = a_waiting_site();

    site.runtime.block_on(async {
        tokio::net::TcpStream::connect(("127.0.0.1", site.port))
            .await
            .expect("el canal deberia aceptar")
            .set_zero_linger()
            .expect("el sistema deberia dejar reiniciar");
    });

    assert_eq!(site.gives_up_with(), FIREFOX);
}

#[test]
fn a_silent_tls_connection_still_open_points_to_the_pending_chromium_prompt() {
    let site = a_waiting_site();

    let _prompting = site.a_silent_tls_connection();

    assert_eq!(site.gives_up_with(), CHROMIUM_PROMPT_PENDING);
}

#[test]
fn a_silent_tls_connection_that_closes_points_to_the_closed_chromium_prompt() {
    let site = a_waiting_site();

    drop(site.a_silent_tls_connection());

    assert_eq!(site.gives_up_with(), CHROMIUM_PROMPT_CLOSED);
}

#[test]
fn one_chromium_connection_still_open_among_closed_ones_keeps_the_prompt_pending() {
    let site = a_waiting_site();

    drop(site.a_silent_tls_connection());
    let _prompting = site.a_silent_tls_connection();
    drop(site.a_silent_tls_connection());

    assert_eq!(site.gives_up_with(), CHROMIUM_PROMPT_PENDING);
}

#[test]
fn a_certificate_alert_points_to_the_local_ca() {
    for reason in [
        None,
        Some(rejecting_for::CERT_REVOKED),
        Some(rejecting_for::PERMITTED_VIOLATION),
    ] {
        let site = a_waiting_site();

        site.reject_the_certificate(reason);

        assert_eq!(site.gives_up_with(), LOCAL_CA, "motivo {reason:?}");
    }
}

#[test]
fn a_tls_1_2_browser_that_rejects_the_certificate_points_to_the_local_ca_too() {
    let site = a_waiting_site();

    site.reject_the_certificate_over_tls_1_2();

    assert_eq!(site.gives_up_with(), LOCAL_CA);
}

#[test]
fn several_failures_of_the_same_kind_are_still_one_cause() {
    let site = a_waiting_site();

    for _ in 0..4 {
        site.reject_the_certificate(None);
    }

    assert_eq!(site.gives_up_with(), LOCAL_CA);
}

#[test]
fn without_connections_there_is_no_cause() {
    assert_eq!(a_waiting_site().gives_up_with(), None);
}

#[test]
fn unrecognised_connections_give_no_cause() {
    let site = a_waiting_site();

    site.say_in_the_clear(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");
    site.say_in_the_clear(&[0x16, 0x03, 0x01, 0x02, 0x00, 0x01]);
    let mut malformed = site.a_silent_tls_connection();
    malformed
        .write_all(b"esto no es una peticion\r\n\r\n")
        .expect("el canal deberia leerlo");
    drop(malformed);
    let _idle = site.a_connection();

    assert_eq!(site.gives_up_with(), None);
}

#[test]
fn unrecognised_connections_do_not_hide_a_recognised_one() {
    let site = a_waiting_site();

    site.say_in_the_clear(b"GET / HTTP/1.1\r\n\r\n");
    drop(site.a_connection());

    assert_eq!(site.gives_up_with(), FIREFOX);
}

#[test]
fn two_different_causes_give_none() {
    let site = a_waiting_site();

    drop(site.a_connection());
    site.reject_the_certificate(None);

    assert_eq!(site.gives_up_with(), None);
}

#[test]
fn the_cause_is_decided_when_the_clock_runs_out_and_never_changes() {
    let site = a_waiting_site();
    let prompting = site.a_silent_tls_connection();

    assert_eq!(site.live.moment(), Some(Moment::Waiting));
    assert_eq!(site.window.shown(), 0, "ninguna señal adelanta la ventana");
    assert_eq!(site.gives_up_with(), CHROMIUM_PROMPT_PENDING);

    drop(prompting);
    drop(site.a_connection());
    std::thread::sleep(Duration::from_millis(300));

    assert_eq!(
        site.live.moment(),
        Some(Moment::Unreachable(CHROMIUM_PROMPT_PENDING))
    );
    assert_eq!(site.window.shown(), 1);
}

#[test]
fn a_request_before_the_clock_runs_out_follows_its_way_despite_the_failures() {
    let site = a_waiting_site();
    for _ in 0..4 {
        site.reject_the_certificate(None);
    }

    let _client = site.ask_for_a_certificate();
    std::thread::sleep(TIME_FOR_THE_BROWSERS + Duration::from_millis(300));

    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn a_request_after_the_clock_runs_out_follows_its_way_despite_the_diagnosis() {
    let site = a_waiting_site();
    drop(site.a_connection());
    assert_eq!(site.gives_up_with(), FIREFOX);

    let _client = site.ask_for_a_certificate();

    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn the_probe_of_another_rfirma_on_the_fixed_port_is_no_sign() {
    let site = a_site_on_the_fixed_port();

    drop(site.a_silent_tls_connection());

    assert_eq!(site.gives_up_with(), None);
}

#[test]
fn a_silent_connection_still_open_on_the_fixed_port_does_count() {
    let site = a_site_on_the_fixed_port();

    drop(site.a_silent_tls_connection());
    let _prompting = site.a_silent_tls_connection();

    assert_eq!(site.gives_up_with(), CHROMIUM_PROMPT_PENDING);
}

#[test]
fn installing_the_local_ca_forgets_the_signs_of_the_previous_wait() {
    let site = a_waiting_site();
    let prompting = site.a_silent_tls_connection();
    site.reject_the_certificate(None);
    assert_eq!(site.gives_up_with(), None, "dos causas distintas");

    assert_eq!(site.install(), Moment::Waiting);
    drop(prompting);
    assert_eq!(site.gives_up_with(), None, "ninguna conexion nueva");

    assert_eq!(site.install(), Moment::Waiting);
    drop(site.a_connection());
    assert_eq!(site.gives_up_with(), FIREFOX, "solo la conexion nueva");
}

#[test]
fn an_idle_connection_of_the_previous_wait_gives_no_sign_when_it_closes_after_installing() {
    let site = a_waiting_site();
    let idle = site.a_connection();
    site.reject_the_certificate(None);
    assert_eq!(site.gives_up_with(), LOCAL_CA);

    assert_eq!(site.install(), Moment::Waiting);
    drop(idle);

    assert_eq!(site.gives_up_with(), None);
}

#[test]
fn an_idle_connection_of_the_previous_wait_does_not_hide_the_cause_of_the_new_one() {
    let site = a_waiting_site();
    let idle = site.a_connection();
    site.reject_the_certificate(None);
    assert_eq!(site.gives_up_with(), LOCAL_CA);

    assert_eq!(site.install(), Moment::Waiting);
    drop(idle);
    site.reject_the_certificate(None);

    assert_eq!(site.gives_up_with(), LOCAL_CA);
}

fn a_waiting_site() -> ASite {
    ASite::launched_with(
        Listening::OnADrawnPort,
        LocalCaReach::NotAnObstacle,
        TIME_FOR_THE_BROWSERS,
    )
}

fn a_site_on_the_fixed_port() -> ASite {
    ASite::launched_with(
        Listening::OnTheFixedPort,
        LocalCaReach::NotAnObstacle,
        TIME_FOR_THE_BROWSERS,
    )
}

/// Los motivos de rechazo de OpenSSL, que elige con ellos la alerta que manda.
mod rejecting_for {
    /// Sale como `certificate_revoked`.
    pub const CERT_REVOKED: i32 = 23;
    /// Sale como `certificate_unknown`, la que mandan Chromium y Safari.
    pub const PERMITTED_VIOLATION: i32 = 47;
}

impl ASite {
    fn a_connection(&self) -> TcpStream {
        TcpStream::connect(("127.0.0.1", self.port)).expect("el canal deberia aceptar")
    }

    fn say_in_the_clear(&self, bytes: &[u8]) {
        self.a_connection()
            .write_all(bytes)
            .expect("el canal deberia leerlo");
    }

    /// Un navegador que confía en la CA local, completa el TLS y no pide nada.
    fn a_silent_tls_connection(&self) -> SslStream<TcpStream> {
        let mut trusted = X509StoreBuilder::new().expect("almacen");
        trusted
            .add_cert(X509::from_pem(&self.ca_pem).expect("la CA local en PEM"))
            .expect("la CA local deberia entrar");
        let mut browser = SslConnector::builder(SslMethod::tls_client()).expect("conector");
        browser.set_cert_store(trusted.build());
        browser
            .build()
            .connect("localhost", self.a_connection())
            .expect("el saludo deberia terminar bien")
    }

    /// Un navegador que no acepta el certificado, con el motivo que da OpenSSL u otro.
    fn reject_the_certificate(&self, reason: Option<i32>) {
        let mut browser = SslConnector::builder(SslMethod::tls_client()).expect("conector");
        if let Some(reason) = reason {
            browser.set_verify_callback(SslVerifyMode::PEER, move |_, chain| {
                // SAFETY: es un código `X509_V_ERR_*` de OpenSSL.
                chain.set_error(unsafe { X509VerifyResult::from_raw(reason) });
                false
            });
        }
        self.fail_the_handshake(browser.build());
    }

    fn reject_the_certificate_over_tls_1_2(&self) {
        let mut browser = SslConnector::builder(SslMethod::tls_client()).expect("conector");
        browser
            .set_max_proto_version(Some(SslVersion::TLS1_2))
            .expect("OpenSSL deberia hablar TLS 1.2");
        self.fail_the_handshake(browser.build());
    }

    /// Lee hasta el final antes de irse: con datos sin leer, el sistema reiniciaría la conexión y la alerta podría perderse.
    fn fail_the_handshake(&self, browser: SslConnector) {
        let connection = self.a_connection();
        let mut rest = connection.try_clone().expect("la misma conexion");
        browser
            .connect("localhost", connection)
            .expect_err("sin la CA local no hay saludo que termine");
        rest.shutdown(Shutdown::Write)
            .expect("la conexion sigue abierta");
        let _ = rest.read_to_end(&mut Vec::new());
    }

    /// Espera a que venza el reloj y devuelve la causa con la que se publica.
    fn gives_up_with(&self) -> Option<ProbableCause> {
        let deadline = std::time::Instant::now() + PATIENCE;
        loop {
            match self.live.moment() {
                Some(Moment::Unreachable(cause)) => return cause,
                other => assert!(
                    std::time::Instant::now() < deadline,
                    "el reloj no vence: {other:?}"
                ),
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
