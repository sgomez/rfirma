//! La espera de la ventana de sede tras instalar la CA local, sobre un canal real (ADR-0005).

#[path = "channel_client/support.rs"]
#[allow(unused_imports)]
mod support;
use support::*;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rfirma_lib::site::adapters::channel::bind_first_free;
use rfirma_lib::site::adapters::codec::V4Codec;
use rfirma_lib::site::adapters::tls::{CaFiles, LocalCaStore};
use rfirma_lib::site::application::errand::{LiveErrand, Moment, NoChannel};
use rfirma_lib::site::application::site::CodecTable;
use rfirma_lib::site::application::startup::{
    attend_site_launch_with_threshold, hold_the_channel, repair_the_local_ca, HeldChannel,
    LocalCaReach, LocalCaTrust, SiteWindow, SiteWindowContent,
};
use rfirma_lib::site::domain::trust_error::TrustError;
use rfirma_lib::site::ports::{Acknowledgement, LocalCaSlots as _, TrustStores};

const THRESHOLD: Duration = Duration::from_millis(400);
const PAST_THE_THRESHOLD: Duration = Duration::from_millis(900);

#[test]
fn installing_the_local_ca_gives_up_again_if_no_request_arrives() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    assert_eq!(site.install(), Moment::Waiting);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(Moment::Unreachable));
}

#[test]
fn installing_the_local_ca_after_giving_up_waits_again_and_gives_up_again() {
    let site = ASite::launched(LocalCaReach::NotAnObstacle);
    std::thread::sleep(PAST_THE_THRESHOLD);
    let shown_before = site.window.shown();

    assert_eq!(site.install(), Moment::Waiting);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(Moment::Unreachable));
    assert_eq!(
        site.window.shown(),
        shown_before + 1,
        "la ventana vuelve a enterarse"
    );
}

#[test]
fn a_request_that_arrives_after_installing_keeps_the_errand_going() {
    let site = ASite::launched(LocalCaReach::Nowhere);
    site.install();

    site.ask_for_a_certificate();
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn a_request_that_arrived_before_installing_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);
    site.ask_for_a_certificate();

    assert_eq!(site.install(), Moment::Waiting);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(Moment::Waiting));
}

#[test]
fn a_repair_without_a_serving_channel_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    let moment = repair_the_local_ca(&site.trust(false), &HeldChannel::default(), &site.live);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(moment, Moment::NoChannel(NoChannel::ChannelNotOpened));
    assert_eq!(site.live.moment(), Some(moment));
}

#[test]
fn a_repair_that_reaches_no_store_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    let moment = repair_the_local_ca(&site.trust(true), &site.held, &site.live);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(moment, Moment::NoChannel(NoChannel::LocalCaMissing));
    assert_eq!(site.live.moment(), Some(moment));
}

struct ASite {
    folder: tempfile::TempDir,
    ca_pem: Vec<u8>,
    port: u16,
    held: HeldChannel,
    live: Arc<LiveErrand>,
    window: Arc<Window>,
    runtime: tokio::runtime::Runtime,
}

impl ASite {
    fn launched(local_ca: LocalCaReach) -> Self {
        let folder = tempfile::tempdir().expect("carpeta");
        let ca = LocalCa::generate(ChannelMark::Native).expect("la CA local deberia generarse");
        slots_in(folder.path())
            .write_serving(&ca)
            .expect("la CA local deberia guardarse");
        let certificate =
            LocalServerCertificate::issued_by(&ca).expect("el certificado deberia emitirse");
        let free = std::net::TcpListener::bind("127.0.0.1:0")
            .expect("puerto efimero")
            .local_addr()
            .expect("atado")
            .port();
        let live = Arc::new(LiveErrand::default());
        let window = Arc::new(Window::default());
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let operations = operations_of(&live);

        let attendance = attend_site_launch_with_threshold(
            &format!("afirma://websocket?ports={free}&v=4&idsession={CREDENTIAL}"),
            &a_codec_table(),
            &|ports, duty| {
                let listener = bind_first_free(ports)?;
                runtime.block_on(serve(listener, &certificate, duty, operations.clone()))
            },
            Arc::clone(&window) as Arc<dyn SiteWindow>,
            &live,
            local_ca,
            THRESHOLD,
        );
        let held = HeldChannel::default();
        hold_the_channel(&held, attendance);

        Self {
            folder,
            ca_pem: ca.certificate_pem().expect("la CA local en PEM"),
            port: free,
            held,
            live,
            window,
            runtime,
        }
    }

    fn trust(&self, stores_refuse: bool) -> LocalCaTrust {
        LocalCaTrust {
            store: Box::new(slots_in(self.folder.path())),
            profiles: vec![PathBuf::from("/perfiles/navegador")],
            stores: Box::new(Stores {
                refuse: stores_refuse,
                ..Stores::default()
            }),
            mark: ChannelMark::Native,
            owners: Vec::new(),
        }
    }

    fn install(&self) -> Moment {
        repair_the_local_ca(&self.trust(false), &self.held, &self.live)
    }

    fn ask_for_a_certificate(&self) {
        self.runtime.block_on(async {
            let mut client = ChannelClient::connect(self.port, Some(&self.ca_pem)).await;
            assert_eq!(
                client.say(&an_operation("selectcert")).await,
                Some("ok".to_owned())
            );
        });
    }
}

fn slots_in(folder: &Path) -> LocalCaStore {
    let slot = |name: &str| {
        CaFiles::new(
            folder.join(format!("{name}.pem")),
            folder.join(format!("{name}.key")),
        )
    };
    LocalCaStore::new(slot("serving"), slot("next"))
}

fn a_delivered_moment() -> Moment {
    Moment::AskingForConsent {
        certificates: Vec::new(),
        not_accepted: 0,
    }
}

fn operations_of(live: &Arc<LiveErrand>) -> SiteOperations {
    let arrived = Arc::clone(live);
    let delivered = Arc::clone(live);
    SiteOperations::of(
        move || arrived.browser_arrived(),
        move |_url, _origin, reply| {
            delivered.note(a_delivered_moment());
            let _ = reply.answer("ok".to_owned());
        },
    )
}

fn a_codec_table() -> CodecTable {
    CodecTable {
        v4: Arc::new(V4Codec),
        v3: Arc::new(rfirma_lib::site::adapters::codec_v3::V3Codec),
        v1: Arc::new(|version| {
            Arc::new(rfirma_lib::site::adapters::codec_v1::V1Codec::new(version))
                as rfirma_lib::site::application::errand::NegotiatedCodec
        }),
        relay: Arc::new(|key, version| {
            Arc::new(rfirma_lib::site::adapters::codec_relay::RelayCodec::new(
                key, version,
            )) as rfirma_lib::site::application::errand::NegotiatedCodec
        }),
    }
}

#[derive(Default)]
struct Window(Mutex<usize>);

impl Window {
    fn shown(&self) -> usize {
        *self.0.lock().expect("candado")
    }
}

impl SiteWindow for Window {
    fn open(&self, _content: SiteWindowContent<'_>) {}
    fn show(&self) {
        *self.0.lock().expect("candado") += 1;
    }
    fn raise(&self) {}
    fn hide(&self) {}
    fn close(&self) {}
    fn errand_ended(&self, _delivered: Acknowledgement) {}
}

#[derive(Default)]
struct Stores {
    refuse: bool,
    trusted: Mutex<Vec<(PathBuf, Vec<u8>)>>,
}

impl TrustStores for Stores {
    fn install(&self, profile: &Path, der: &[u8], _nickname: &str) -> Result<(), TrustError> {
        if !self.refuse {
            self.trusted
                .lock()
                .expect("candado")
                .push((profile.to_path_buf(), der.to_vec()));
        }
        Ok(())
    }

    fn trust_of(&self, profile: &Path, der: &[u8]) -> Result<Option<u32>, TrustError> {
        Ok(self
            .trusted
            .lock()
            .expect("candado")
            .iter()
            .any(|(where_, inside)| where_ == profile && inside == der)
            .then_some(0x38))
    }

    fn withdraw(&self, _profile: &Path, _der: &[u8]) -> Result<(), TrustError> {
        Ok(())
    }

    fn local_cas(&self, _profile: &Path) -> Result<Vec<Vec<u8>>, TrustError> {
        Ok(Vec::new())
    }
}
