//! Andamiaje de `channel_retry.rs`: una invocación de sede con el canal de producción, una ventana doblada que apunta lo que se le pide y una mesa cuyo token no pide nada.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE;
use base64::Engine as _;

use rfirma_lib::identity::domain::certificate::{
    Capacity, CertificateRef, CertificateStatus, ListedCertificate, TokenCertificate,
};
use rfirma_lib::identity::domain::error::TokenError;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::identity::domain::secret::StoreSecret;
use rfirma_lib::identity::domain::site_default::SiteDefaultCertificate;
use rfirma_lib::identity::domain::store::{Store, StoreClass};
use rfirma_lib::signing::domain::bridge::{BridgeError, Format, SignatureVerdict};
use rfirma_lib::site::adapters::batch_services::RelayBatchServices;
use rfirma_lib::site::adapters::codec::V4Codec;
use rfirma_lib::site::adapters::codec_v3::V3Codec;
use rfirma_lib::site::adapters::scratch::RealScratch;
use rfirma_lib::site::adapters::tls::{CaFiles, LocalCaStore};
use rfirma_lib::site::adapters::transport::LoopbackWss;
use rfirma_lib::site::adapters::triphase_server::HttpTriphaseServer;
use rfirma_lib::site::application::errand::{self, ErrandDesk, LiveErrand, Moment};
use rfirma_lib::site::application::site::{Attendance, CodecTable};
use rfirma_lib::site::application::startup::{
    attend_site_launch, LocalCaReach, SiteWindow, SiteWindowContent,
};
use rfirma_lib::site::domain::signing::{SigningRefusal, SiteSignature};
use rfirma_lib::site::ports::{
    Acknowledgement, FilterEngine, Neighbours, PolicyEngine, SiteSigningRequest, Transport as _,
    ValidationEngine,
};

use crate::support::channel::*;

pub const THE_CERTIFICATE: &str = "certificado";

/// Un plazo que no vence mientras dura una prueba.
pub const LONG: Duration = Duration::from_secs(3600);

type Steps = Arc<Mutex<Vec<&'static str>>>;

struct AWindow(Steps);

impl AWindow {
    fn note(&self, step: &'static str) {
        self.0.lock().expect("candado").push(step);
    }
}

impl SiteWindow for AWindow {
    fn open(&self, _content: SiteWindowContent<'_>) {
        self.note("abierta");
    }
    fn show(&self) {
        self.note("enseñada");
    }
    fn raise(&self) {
        self.note("delante");
    }
    fn hide(&self) {
        self.note("oculta");
    }
    fn close(&self) {
        self.note("cerrada");
    }
    fn errand_ended(&self, _delivered: Acknowledgement) {}
}

/// La mesa doblada: lo que contestan los motores y, si se quiere, un token que se queda pidiendo el PIN.
#[derive(Clone, Default)]
pub struct ADesk {
    properties: &'static str,
    asks_to_confirm: bool,
    pin: Option<Arc<PinDialog>>,
}

struct PinDialog {
    opened: Mutex<Sender<()>>,
    typed: Mutex<Receiver<()>>,
}

impl ADesk {
    /// La mesa en la que la sede pide validar las firmas previas y el validador pregunta.
    pub fn asking_to_confirm() -> Self {
        Self {
            properties: "checkSignatures=true\n",
            asks_to_confirm: true,
            ..Self::default()
        }
    }

    /// La mesa en la que la sede pide que la persona marque el área de la firma visible.
    pub fn asking_for_the_area() -> Self {
        Self {
            properties: "visibleSignature=want\n",
            ..Self::default()
        }
    }

    /// La mesa con el diálogo del PIN abierto hasta que se teclee, y quien avisa y quien teclea.
    pub fn asking_for_the_pin() -> (Self, Receiver<()>, Sender<()>) {
        let (opened, waits_for_the_dialog) = channel();
        let (types, typed) = channel();
        let desk = Self {
            pin: Some(Arc::new(PinDialog {
                opened: Mutex::new(opened),
                typed: Mutex::new(typed),
            })),
            ..Self::default()
        };
        (desk, waits_for_the_dialog, types)
    }

    pub fn with<R>(&self, call: impl FnOnce(&ErrandDesk<'_, Self, Self>) -> R) -> R {
        let folder = tempfile::tempdir().expect("carpeta de paso");
        call(&ErrandDesk {
            engine: self,
            policies: self,
            validation: self,
            neighbours: self,
            scratch_dir: folder.path().to_path_buf(),
            scratch: Arc::new(RealScratch),
            batch: Arc::new(RelayBatchServices::default()),
            triphase: Arc::new(HttpTriphaseServer::default()),
        })
    }
}

impl FilterEngine for ADesk {
    fn select(&self, _filter: &str, _certificates: &str) -> Result<Vec<usize>, BridgeError> {
        Ok(vec![0])
    }
}

impl PolicyEngine for ADesk {
    fn expand(&self, _params: &str, _format: &str, _length: usize) -> Result<String, BridgeError> {
        Ok(self.properties.to_owned())
    }
}

impl ValidationEngine for ADesk {
    fn verdict_of(
        &self,
        _document: &str,
        _format: Format,
    ) -> Result<SignatureVerdict, BridgeError> {
        Ok(if self.asks_to_confirm {
            SignatureVerdict::ConfirmationNeeded {
                parameter: "allowSigningLtsSignature".to_owned(),
                message_code: "ProtocolLauncher.65".to_owned(),
            }
        } else {
            SignatureVerdict::Valid
        })
    }
}

impl Neighbours for ADesk {
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError> {
        let reference = CertificateRef::new(
            Store::module(PathBuf::from("/token/de/pruebas.so")),
            "pruebas",
            "FIRMA",
            None,
        );
        Ok(vec![TokenCertificate::new(reference, vec![0x30, 0x00])])
    }

    fn rows_of(&self, found: Vec<TokenCertificate>) -> Vec<ListedCertificate> {
        found.iter().map(|_| the_row()).collect()
    }

    fn discovered_module(&self, _library: &str) -> Option<PathBuf> {
        None
    }

    fn usable<'a>(
        &self,
        found: &'a [TokenCertificate],
        _handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError> {
        Ok(&found[0])
    }

    fn automatic_selection_honoured(&self) -> bool {
        false
    }

    fn site_default(&self) -> Option<SiteDefaultCertificate> {
        None
    }

    fn save_site_default(&self, _chosen: Option<&TokenCertificate>) {
        unreachable!("ninguna prueba guarda el certificado por defecto")
    }

    fn sha1_allowed(&self) -> bool {
        false
    }

    fn open_unrecorded(&self, _path: PathBuf) -> String {
        "documento".to_owned()
    }

    fn begin(&self, _request: SiteSigningRequest<'_>) -> Result<StoreSecret, SigningRefusal> {
        if let Some(pin) = &self.pin {
            let _ = pin.opened.lock().expect("candado").send(());
            let _ = pin.typed.lock().expect("candado").recv();
        }
        Ok(StoreSecret::TypedOnScreen)
    }

    fn sign_on_token(&self, _secret: &ProtectedSecret) -> Result<(), SigningRefusal> {
        unimplemented!("ninguna prueba firma de verdad")
    }

    fn finish(&self) -> Result<SiteSignature, SigningRefusal> {
        unimplemented!("ninguna prueba firma de verdad")
    }

    fn the_pdf_password(&self, _after_a_wrong_one: bool) -> Option<String> {
        None
    }

    fn secret_of(&self, _certificate: &TokenCertificate) -> Result<StoreSecret, SigningRefusal> {
        Ok(StoreSecret::TypedOnScreen)
    }

    fn sign(
        &self,
        _certificate: &TokenCertificate,
        _secret: &ProtectedSecret,
        _algorithm: &str,
        _data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal> {
        unimplemented!("ninguna prueba firma de verdad")
    }
}

fn the_row() -> ListedCertificate {
    ListedCertificate {
        id: THE_CERTIFICATE.to_owned(),
        label: "FIRMA".to_owned(),
        holder_name: String::new(),
        stamped_signer: String::new(),
        given_name: String::new(),
        surname: String::new(),
        id_number: String::new(),
        organization_identifier: None,
        capacity: Capacity::Personal,
        issuer: String::new(),
        certificate_serial_number: String::new(),
        store: StoreClass::Card,
        stores: vec![StoreClass::Card],
        from_a_dnie: false,
        status: CertificateStatus::Valid { not_after: 0 },
        remembered: false,
        site_default: false,
        stuck: false,
        installed: false,
    }
}

/// Una invocación de sede atendida, con su canal abierto.
pub struct ALaunch {
    pub live: Arc<LiveErrand>,
    pub desk: ADesk,
    steps: Steps,
    port: u16,
    _attendance: Mutex<Attendance>,
    ca_pem: Vec<u8>,
    runtime: tokio::runtime::Runtime,
    _folder: tempfile::TempDir,
}

impl ALaunch {
    /// Protocolo 4, con el plazo entre dos veces que se trae la ventana.
    pub fn raising_at_most_every(interval: Duration, desk: ADesk) -> Self {
        let free = std::net::TcpListener::bind("127.0.0.1:0")
            .expect("puerto efimero")
            .local_addr()
            .expect("atado")
            .port();
        Self::of(
            &format!("afirma://websocket?ports={free}&v=4&idsession={CREDENTIAL}"),
            interval,
            desk,
        )
    }

    pub fn of(url: &str, interval: Duration, desk: ADesk) -> Self {
        let folder = tempfile::tempdir().expect("carpeta");
        let (store, ca_pem) = a_store_in(folder.path());
        let live = Arc::new(LiveErrand::raising_at_most_every(interval));
        let transport = LoopbackWss::new(store, the_inbox(&live, &desk));
        let steps = Steps::default();
        let attendance = attend_site_launch(
            url,
            &the_codecs(),
            &|location, duty| transport.open(location, duty),
            Arc::new(AWindow(Arc::clone(&steps))),
            &live,
            LocalCaReach::NotAnObstacle,
        );
        let Attendance::Serving { channel, .. } = &attendance else {
            panic!("la invocacion era buena: {attendance:?}");
        };
        Self {
            port: channel.port(),
            live,
            desk,
            steps,
            _attendance: Mutex::new(attendance),
            ca_pem,
            runtime: tokio::runtime::Runtime::new().expect("runtime"),
            _folder: folder,
        }
    }

    pub fn a_client(&self) -> ChannelClient {
        self.wait(ChannelClient::connect(self.port, Some(&self.ca_pem)))
    }

    pub fn wait<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        self.runtime.block_on(future)
    }

    /// Manda un mensaje sin esperar respuesta.
    pub fn send(&self, client: &mut ChannelClient, message: &str) {
        self.wait(client.socket.send(Message::text(message.to_owned())))
            .expect("el canal deberia aceptar el mensaje");
    }

    pub fn say(&self, client: &mut ChannelClient, message: &str) -> Option<String> {
        self.wait(client.say(message))
    }

    /// El siguiente mensaje que recibe la sede.
    pub fn hear(&self, client: &mut ChannelClient) -> String {
        let received = self.wait(async {
            tokio::time::timeout(PATIENCE, client.socket.next())
                .await
                .expect("la respuesta deberia llegar")
        });
        received
            .expect("hay mensaje")
            .expect("y se lee")
            .into_text()
            .expect("es texto")
            .as_str()
            .to_owned()
    }

    /// Manda la operación y espera a que la ventana enseñe el momento.
    pub fn ask(&self, client: &mut ChannelClient, operation: &str, asked: fn(&Moment) -> bool) {
        self.send(client, operation);
        self.until_asked(asked);
    }

    pub fn until_asked(&self, asked: fn(&Moment) -> bool) {
        until(|| self.live.moment().as_ref().is_some_and(asked));
    }

    pub fn decline(&self) {
        errand::decline(&self.live);
    }

    pub fn consent(&self) {
        self.desk
            .with(|desk| errand::consent(desk, errand::Choice::of(THE_CERTIFICATE), &self.live))
            .expect("la persona consiente");
    }

    /// Cuántas veces se ha traído la ventana delante.
    pub fn raised(&self) -> usize {
        self.steps()
            .iter()
            .filter(|step| **step == "delante")
            .count()
    }

    pub fn steps(&self) -> Vec<&'static str> {
        self.steps.lock().expect("candado").clone()
    }

    /// Espera a que la ventana se haya traído `times` veces.
    pub fn until_raised(&self, times: usize) {
        until(|| self.raised() == times);
    }
}

fn until(reached: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + PATIENCE;
    while !reached() {
        assert!(
            std::time::Instant::now() < deadline,
            "no ha llegado a pasar"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn a_store_in(folder: &Path) -> (LocalCaStore, Vec<u8>) {
    let slot = |name: &str| {
        CaFiles::new(
            folder.join(format!("{name}.pem")),
            folder.join(format!("{name}.key")),
        )
    };
    let store = LocalCaStore::new(slot("serving"), slot("next"));
    let ca = LocalCa::generate(ChannelMark::Native).expect("la CA local deberia generarse");
    store.write(&ca).expect("la CA local deberia guardarse");
    (store, ca.certificate_pem().expect("la CA local en PEM"))
}

fn the_codecs() -> CodecTable {
    CodecTable {
        v4: Arc::new(V4Codec),
        v3: Arc::new(V3Codec),
        v1: Arc::new(|_| unimplemented!("aqui no se habla `service`")),
        relay: Arc::new(|_, _| unimplemented!("aqui no hay servidor intermedio")),
    }
}

fn the_inbox(live: &Arc<LiveErrand>, desk: &ADesk) -> SiteOperations {
    let (noticed, delivered) = (Arc::clone(live), Arc::clone(live));
    let desk = desk.clone();
    errand::inbox_to_the_errand(
        move |notice| notice(&noticed),
        move |url, _origin, reply| {
            desk.with(|desk| errand::attend(desk, url, reply, &delivered));
        },
    )
}

pub fn echo() -> String {
    format!("echo=-idsession={CREDENTIAL}@EOF")
}

pub fn a_signature(format: &str, document: &[u8]) -> String {
    format!(
        "afirma://sign?op=sign&idsession={CREDENTIAL}&format={format}&algorithm=SHA256withRSA&dat={}",
        URL_SAFE.encode(document)
    )
}

pub fn a_save() -> String {
    format!(
        "afirma://save?op=save&idsession={CREDENTIAL}&dat={}",
        URL_SAFE.encode(b"contenido")
    )
}
