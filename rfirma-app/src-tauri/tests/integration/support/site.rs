//! Una sede de prueba: el arranque real sobre un canal real, con el reloj acortado y una ventana que cuenta lo que se le pide.

use super::channel::*;

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

use rfirma_lib::site::adapters::channel::{bind_first_free, LoopbackListeners};
use rfirma_lib::site::adapters::codec::V4Codec;
use rfirma_lib::site::adapters::tls::{CaFiles, LocalCaStore};
use rfirma_lib::site::application::errand::{inbox_to_the_errand, LiveErrand, Moment};
use rfirma_lib::site::application::site::{Attendance, CodecTable};
use rfirma_lib::site::application::startup::{
    attend_site_launch_with_threshold, hold_the_channel, repair_the_local_ca, HeldChannel,
    LocalCaReach, LocalCaTrust, SiteWindow, SiteWindowContent,
};
use rfirma_lib::site::domain::channel::ChannelLocation;
use rfirma_lib::site::domain::trust_error::TrustError;
use rfirma_lib::site::ports::{Acknowledgement, LocalCaSlots as _, TrustStores};

pub const THRESHOLD: Duration = Duration::from_millis(400);
pub const PAST_THE_THRESHOLD: Duration = Duration::from_millis(900);

/// Dónde escucha el canal de la sede de prueba.
#[derive(Clone, Copy)]
pub enum Listening {
    OnADrawnPort,
    /// Como el del protocolo v3, pero en un puerto libre para no pelearse por el suyo.
    OnTheFixedPort,
}

pub struct ASite {
    folder: tempfile::TempDir,
    pub ca_pem: Vec<u8>,
    pub port: u16,
    pub held: HeldChannel,
    pub live: Arc<LiveErrand>,
    pub window: Arc<Window>,
    pub runtime: tokio::runtime::Runtime,
}

impl ASite {
    pub fn launched(local_ca: LocalCaReach) -> Self {
        Self::launched_with(Listening::OnADrawnPort, local_ca, THRESHOLD)
    }

    pub fn launched_with(
        listening: Listening,
        local_ca: LocalCaReach,
        threshold: Duration,
    ) -> Self {
        let folder = tempfile::tempdir().expect("carpeta");
        let ca = LocalCa::generate(ChannelMark::Native).expect("la CA local deberia generarse");
        slots_in(folder.path())
            .write_serving(&ca)
            .expect("la CA local deberia guardarse");
        let certificate =
            LocalServerCertificate::issued_by(&ca).expect("el certificado deberia emitirse");
        let live = Arc::new(LiveErrand::default());
        let window = Arc::new(Window::default());
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let operations = operations_of(&live);

        let attendance = attend_site_launch_with_threshold(
            &match listening {
                Listening::OnADrawnPort => {
                    let drawn = a_free_port();
                    format!("afirma://websocket?ports={drawn}&v=4&idsession={CREDENTIAL}")
                }
                Listening::OnTheFixedPort => {
                    format!("afirma://websocket?v=3&idsession={CREDENTIAL}")
                }
            },
            &a_codec_table(),
            &|location, duty| {
                let listener = bound_to_a_free_port(location);
                runtime.block_on(serve(listener, &certificate, duty, operations.clone()))
            },
            Arc::clone(&window) as Arc<dyn SiteWindow>,
            &live,
            local_ca,
            threshold,
        );
        let Attendance::Serving { channel, .. } = &attendance else {
            panic!("la invocacion era buena: {attendance:?}");
        };
        let port = channel.port();
        let held = HeldChannel::default();
        hold_the_channel(&held, attendance);

        Self {
            folder,
            ca_pem: ca.certificate_pem().expect("la CA local en PEM"),
            port,
            held,
            live,
            window,
            runtime,
        }
    }

    pub fn trust(&self, stores_refuse: bool) -> LocalCaTrust {
        self.trust_in(Stores {
            refuse: stores_refuse,
            ..Stores::default()
        })
    }

    fn trust_in(&self, stores: Stores) -> LocalCaTrust {
        LocalCaTrust {
            store: Box::new(slots_in(self.folder.path())),
            profiles: vec![PathBuf::from("/perfiles/navegador")],
            stores: Box::new(stores),
            mark: ChannelMark::Native,
            owners: Vec::new(),
        }
    }

    pub fn install(&self) -> Moment {
        repair_the_local_ca(&self.trust(false), &self.held, &self.live)
    }

    /// Instala la CA local y, con el almacén a medio escribir, hace `meanwhile`.
    pub fn install_while<T>(&self, meanwhile: impl FnOnce() -> T) -> (Moment, T) {
        let (reached, installing) = mpsc::channel();
        let (resume, resumed) = mpsc::channel();
        let trust = self.trust_in(Stores {
            pause: Some(Pause {
                reached,
                resumed: Mutex::new(resumed),
            }),
            ..Stores::default()
        });
        std::thread::scope(|scope| {
            let repair = scope.spawn(|| repair_the_local_ca(&trust, &self.held, &self.live));
            installing
                .recv_timeout(PATIENCE)
                .expect("la reparacion deberia llegar al almacen");
            let outcome = meanwhile();
            drop(resume);
            (repair.join().expect("la reparacion acaba"), outcome)
        })
    }

    /// Pide un certificado y deja conectado al cliente, que al irse acabaría el trámite.
    pub fn ask_for_a_certificate(&self) -> ChannelClient {
        self.runtime.block_on(async {
            let mut client = ChannelClient::connect(self.port, Some(&self.ca_pem)).await;
            assert_eq!(
                client.say(&an_operation("selectcert")).await,
                Some("ok".to_owned())
            );
            client
        })
    }
}

/// Otra prueba puede quedarse con el puerto entre sortearlo y atarlo: se sortea hasta atar uno.
fn bound_to_a_free_port(location: &ChannelLocation) -> LoopbackListeners {
    std::iter::repeat_with(a_free_port)
        .take(20)
        .find_map(|port| {
            bind_first_free(&match location {
                ChannelLocation::Fixed(_) => ChannelLocation::Fixed(port),
                _ => ChannelLocation::Drawn(vec![port]),
            })
            .ok()
        })
        .expect("algun puerto efimero deberia estar libre")
}

fn a_free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("puerto efimero")
        .local_addr()
        .expect("atado")
        .port()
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

pub fn a_delivered_moment() -> Moment {
    Moment::AskingForConsent {
        certificates: Vec::new(),
        not_accepted: 0,
    }
}

fn operations_of(live: &Arc<LiveErrand>) -> SiteOperations {
    let noticed = Arc::clone(live);
    let delivered = Arc::clone(live);
    inbox_to_the_errand(
        move |notice| notice(&noticed),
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
pub struct Window(Mutex<usize>);

impl Window {
    pub fn shown(&self) -> usize {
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

/// Detiene la instalación hasta que se suelte el otro extremo de `resumed`.
struct Pause {
    reached: mpsc::Sender<()>,
    resumed: Mutex<mpsc::Receiver<()>>,
}

#[derive(Default)]
struct Stores {
    refuse: bool,
    pause: Option<Pause>,
    trusted: Mutex<Vec<(PathBuf, Vec<u8>)>>,
}

impl TrustStores for Stores {
    fn install(&self, profile: &Path, der: &[u8], _nickname: &str) -> Result<(), TrustError> {
        if let Some(pause) = &self.pause {
            let _ = pause.reached.send(());
            let _ = pause.resumed.lock().expect("candado").recv();
        }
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
