//! Cliente real sobre loopback para el transporte `service` (TD-10, issue #683).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE;
use base64::Engine as _;
use native_tls::{Certificate, TlsConnector};
use rfirma_lib::site::adapters::codec::V4Codec;
use rfirma_lib::site::adapters::codec_relay::RelayCodec;
use rfirma_lib::site::adapters::codec_v1::V1Codec;
use rfirma_lib::site::adapters::codec_v3::V3Codec;
use rfirma_lib::site::adapters::service::RawTlsService;
use rfirma_lib::site::adapters::tls::{CaFiles, LocalCaStore};
use rfirma_lib::site::application::errand::{LiveErrand, Moment, NegotiatedCodec, Transport};
use rfirma_lib::site::application::site::{Attendance, CodecTable};
use rfirma_lib::site::application::startup::{
    attend_site_launch_with_threshold, LocalCaReach, SiteWindow, SiteWindowContent,
};
use rfirma_lib::site::domain::channel::{ChannelDuty, ChannelLocation};
use rfirma_lib::site::domain::local_ca::{ChannelMark, LocalCa};
use rfirma_lib::site::domain::protocol::{AfirmaUrl, ChannelCredential, NegotiatedCredential};
use rfirma_lib::site::ports::{Acknowledgement, Inbox, ReplyHandle};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const CREDENTIAL: &str = "8jAkPZfRw2mQxN4TbYuL";

/// Conexion TLS cruda con `SO_LINGER` a cero: al cerrarla el sistema manda un RST en vez de un
/// cierre ordenado, igual que exige la prueba equivalente del websocket con un cliente ya ido.
async fn a_linger_free_connection(
    port: u16,
    ca_pem: &[u8],
) -> tokio_native_tls::TlsStream<tokio::net::TcpStream> {
    let mut builder = TlsConnector::builder();
    builder.add_root_certificate(Certificate::from_pem(ca_pem).expect("la CA local en PEM"));
    let connector: tokio_native_tls::TlsConnector = builder
        .build()
        .expect("el conector deberia construirse")
        .into();

    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("el socket deberia conectarse");
    // `std::net::TcpStream::set_linger` sigue inestable (rust#88494): usamos la de tokio, que
    // solo bloquearia el hilo en el cierre con un plazo mayor que cero.
    #[allow(deprecated)]
    tcp.set_linger(Some(Duration::ZERO))
        .expect("SO_LINGER deberia aceptarse");

    connector
        .connect("localhost", tcp)
        .await
        .expect("el saludo TLS deberia terminar bien")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_acknowledgement_is_not_fulfilled_for_a_service_client_already_gone() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let ca = LocalCa::generate(ChannelMark::Native).expect("la CA local deberia generarse");
    let ca_pem = ca.certificate_pem().expect("la CA local en PEM");
    let store = LocalCaStore::new(
        CaFiles::new(
            directory.path().join("ca.pem"),
            directory.path().join("ca.key"),
        ),
        CaFiles::new(
            directory.path().join("ca-next.pem"),
            directory.path().join("ca-next.key"),
        ),
    );
    store.write(&ca).expect("la CA deberia guardarse");

    let held: Arc<Mutex<Option<ReplyHandle>>> = Arc::new(Mutex::new(None));
    let keeping = Arc::clone(&held);
    let inbox = Inbox::for_operations(move |_url: AfirmaUrl, _origin, reply: ReplyHandle| {
        *keeping.lock().expect("el candado") = Some(reply);
    });
    let transport = RawTlsService::new(store, inbox);
    let duty = ChannelDuty::Serve(NegotiatedCredential::Required(
        ChannelCredential::parse(CREDENTIAL).expect("veinte alfanumericos son credencial"),
    ));
    // `RawTlsService::open` bloquea su propio hilo con `block_on`, igual que en la medicion del
    // timeout de inactividad de este mismo transporte.
    let mut channel = tokio::task::spawn_blocking(move || {
        transport.open(&ChannelLocation::Service(vec![0]), duty)
    })
    .await
    .expect("el hilo bloqueante deberia terminar")
    .expect("el transporte service deberia levantarse");
    channel.start();

    let operation = URL_SAFE.encode("afirma://selectcert?op=selectcert");
    let mut client = a_linger_free_connection(channel.port(), &ca_pem).await;
    client
        .write_all(format!("cmd={operation}idsession={CREDENTIAL}@EOF").as_bytes())
        .await
        .expect("la operacion deberia salir");

    while held.lock().expect("el candado").is_none() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let reply = held
        .lock()
        .expect("el candado")
        .take()
        .expect("el tramite recibio el asa");

    drop(client);
    tokio::time::sleep(Duration::from_millis(100)).await;

    let acknowledgement = reply.answer("CANCEL".to_owned());

    assert!(
        !acknowledgement.wait(Duration::from_millis(300)),
        "el cliente ya se ha ido: el acuse no deberia cumplirse"
    );
}

struct RecordingWindow(Arc<Mutex<Vec<String>>>);

impl SiteWindow for RecordingWindow {
    fn open(&self, _content: SiteWindowContent<'_>) {
        self.0.lock().expect("candado").push("open".to_owned());
    }
    fn show(&self) {
        self.0.lock().expect("candado").push("show".to_owned());
    }
    fn raise(&self) {
        self.0.lock().expect("candado").push("raise".to_owned());
    }
    fn hide(&self) {}
    fn close(&self) {}
    fn errand_ended(&self, _delivered: Acknowledgement) {}
}

fn a_codec_table() -> CodecTable {
    CodecTable {
        v4: Arc::new(V4Codec),
        v3: Arc::new(V3Codec),
        v1: Arc::new(|version| Arc::new(V1Codec::new(version)) as NegotiatedCodec),
        relay: Arc::new(|key, version| Arc::new(RelayCodec::new(key, version)) as NegotiatedCodec),
    }
}

fn recording_inbox(
    live: &Arc<LiveErrand>,
    events: &Arc<Mutex<Vec<String>>>,
    moment: Moment,
) -> Inbox {
    Inbox::of(
        {
            let live = Arc::clone(live);
            let events = Arc::clone(events);
            move || {
                events.lock().expect("candado").push("arrived".to_owned());
                live.browser_arrived();
            }
        },
        {
            let live = Arc::clone(live);
            let events = Arc::clone(events);
            move |_url: AfirmaUrl, _origin, reply: ReplyHandle| {
                events.lock().expect("candado").push("deliver".to_owned());
                live.note(moment.clone());
                let _ = reply.answer("ok".to_owned());
            }
        },
    )
}

async fn send_selectcert_over_service(port: u16, ca_pem: &[u8]) -> Vec<u8> {
    let mut client = a_linger_free_connection(port, ca_pem).await;
    let command = URL_SAFE.encode("afirma://selectcert?op=selectcert");
    client
        .write_all(format!("cmd={command}idsession={CREDENTIAL}@EOF").as_bytes())
        .await
        .expect("la orden deberia salir");
    let mut response = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), client.read_to_end(&mut response))
        .await
        .expect("la respuesta deberia llegar")
        .expect("la respuesta deberia leerse");
    response
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_launch_prepares_the_window_and_timer_before_accepting_connections() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let ca = LocalCa::generate(ChannelMark::Native).expect("la CA local deberia generarse");
    let ca_pem = ca.certificate_pem().expect("la CA local en PEM");
    let store = LocalCaStore::new(
        CaFiles::new(
            directory.path().join("ca.pem"),
            directory.path().join("ca.key"),
        ),
        CaFiles::new(
            directory.path().join("ca-next.pem"),
            directory.path().join("ca-next.key"),
        ),
    );
    store.write(&ca).expect("la CA deberia guardarse");

    let free = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("puerto efimero")
        .local_addr()
        .expect("atado")
        .port();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let live = Arc::new(LiveErrand::default());
    let delivered_moment = Moment::AskingForConsent {
        certificates: Vec::new(),
        not_accepted: 0,
    };
    let raw_service = RawTlsService::new(
        store,
        recording_inbox(&live, &events, delivered_moment.clone()),
    );
    let url = format!("afirma://service?ports={free}&v=1&idsession={CREDENTIAL}");
    let client_handle = Mutex::new(None);
    let runtime = tokio::runtime::Handle::current();

    let (attendance, client) = tokio::task::spawn_blocking({
        let live = Arc::clone(&live);
        let events = Arc::clone(&events);
        move || {
            let attendance = attend_site_launch_with_threshold(
                &url,
                &a_codec_table(),
                &|location, duty| {
                    let channel = raw_service.open(location, duty)?;
                    let port = channel.port();
                    let ca_pem = ca_pem.clone();
                    *client_handle.lock().expect("candado") =
                        Some(runtime.spawn(async move {
                            send_selectcert_over_service(port, &ca_pem).await
                        }));
                    std::thread::sleep(Duration::from_millis(50));
                    Ok(channel)
                },
                Arc::new(RecordingWindow(events)),
                &live,
                LocalCaReach::NotAnObstacle,
                Duration::from_millis(80),
            );
            (
                attendance,
                client_handle
                    .into_inner()
                    .expect("candado")
                    .expect("el cliente se lanzo"),
            )
        }
    })
    .await
    .expect("el hilo bloqueante deberia terminar");

    assert!(matches!(attendance, Attendance::Serving { .. }));
    assert!(!client
        .await
        .expect("el cliente deberia terminar")
        .is_empty());

    tokio::time::sleep(Duration::from_millis(120)).await;

    assert!(live.is_revealed());
    assert_eq!(live.moment(), Some(delivered_moment));
    let recorded = events.lock().expect("candado").clone();
    assert_eq!(recorded.first().map(String::as_str), Some("open"));
    assert!(recorded.iter().any(|event| event == "show"));
}
