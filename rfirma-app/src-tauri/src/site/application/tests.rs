//! Los dobles de los puertos de `site`: las ranuras de la CA local en memoria, los servlets del servidor intermedio y los certificados tal como los ve un trámite.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::identity::application::certificates::ListedCertificates;
use crate::identity::domain::certificate::{ListedCertificate, TokenCertificate};
use crate::identity::domain::error::TokenError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::identity::ports::CertificateMemory;
use crate::signing::domain::bridge::{BridgeError, Format, SignatureVerdict};
use crate::site::domain::batch::{BatchFormat, TriphaseData};
use crate::site::domain::batch_error::{BatchError, Situation as BatchSituation};
use crate::site::domain::local_ca::LocalCa;
use crate::site::domain::protocol::{DataSource, DownloadError, Refusal, SiteOperation};
use crate::site::domain::relay_error::{RelayError, Situation as RelaySituation};
use crate::site::domain::signing::{SigningRefusal, SiteSignature};
use crate::site::domain::tls_error::{Situation as TlsSituation, TlsError};
use crate::site::ports::{
    BatchServices, LocalCaSlots, Neighbours, Servlets, SiteSigningRequest, ValidationEngine,
};

/// Las dos ranuras de la CA local en memoria, escribibles o no.
#[derive(Default)]
pub(crate) struct InMemoryCaSlots {
    serving: Mutex<Option<LocalCa>>,
    next: Mutex<Option<LocalCa>>,
    unwritable: bool,
}

impl InMemoryCaSlots {
    /// Unas ranuras de solo lectura con la CA dada ya sirviendo.
    pub(crate) fn unwritable_serving(ca: LocalCa) -> Self {
        Self {
            serving: Mutex::new(Some(ca)),
            unwritable: true,
            ..Self::default()
        }
    }

    fn writing(&self) -> Result<(), TlsError> {
        if self.unwritable {
            return Err(TlsError::new(
                TlsSituation::MaterialUnwritable,
                "estas ranuras no dejan escribir",
            ));
        }
        Ok(())
    }
}

impl LocalCaSlots for InMemoryCaSlots {
    fn serving(&self) -> Result<Option<LocalCa>, TlsError> {
        Ok(crate::lock(&self.serving).clone())
    }

    fn write_serving(&self, ca: &LocalCa) -> Result<(), TlsError> {
        self.writing()?;
        *crate::lock(&self.serving) = Some(ca.clone());
        Ok(())
    }

    fn next(&self) -> Result<Option<LocalCa>, TlsError> {
        Ok(crate::lock(&self.next).clone())
    }

    fn write_next(&self, ca: &LocalCa) -> Result<(), TlsError> {
        self.writing()?;
        *crate::lock(&self.next) = Some(ca.clone());
        Ok(())
    }

    fn promote_next(&self) -> Result<Option<LocalCa>, TlsError> {
        self.writing()?;
        let promoted = crate::lock(&self.next).take();
        if let Some(ca) = &promoted {
            *crate::lock(&self.serving) = Some(ca.clone());
        }
        Ok(promoted)
    }

    fn forget_next(&self) -> Result<(), TlsError> {
        self.writing()?;
        *crate::lock(&self.next) = None;
        Ok(())
    }

    fn forget_serving(&self) -> Result<(), TlsError> {
        self.writing()?;
        *crate::lock(&self.serving) = None;
        Ok(())
    }
}

/// Los servlets del servidor intermedio en memoria: lo guardado por identificador, y las esperas pedidas.
#[derive(Default)]
pub(crate) struct InMemoryServlets {
    stored: Mutex<BTreeMap<String, String>>,
    waited: Mutex<Vec<String>>,
    unreachable: bool,
    untrusted: bool,
}

impl InMemoryServlets {
    /// Unos servlets cuyo servidor presenta un certificado TLS que el sistema no reconoce.
    pub(crate) fn untrusted() -> Self {
        Self {
            untrusted: true,
            ..Self::default()
        }
    }

    /// Unos servlets que nunca responden, como si la sede no tuviera red.
    pub(crate) fn unreachable() -> Self {
        Self {
            unreachable: true,
            ..Self::default()
        }
    }

    /// Los identificadores por los que se pidió esperar, en el orden en que se pidieron.
    pub(crate) fn waited_ids(&self) -> Vec<String> {
        crate::lock(&self.waited).clone()
    }

    fn reaching(&self) -> Result<(), RelayError> {
        if self.untrusted {
            return Err(RelayError::untrusted(
                UNTRUSTED_SERVLET,
                "certificate verify failed",
            ));
        }
        if self.unreachable {
            return Err(RelayError::new(
                RelaySituation::ServletUnreachable,
                "este servlet no responde",
            ));
        }
        Ok(())
    }
}

impl Servlets for InMemoryServlets {
    fn retrieve(&self, _service_url: &str, id: &str) -> Result<String, RelayError> {
        self.reaching()?;
        crate::lock(&self.stored).get(id).cloned().ok_or_else(|| {
            RelayError::new(
                RelaySituation::ServletUnreachable,
                "no hay datos guardados para ese identificador",
            )
        })
    }

    fn store(&self, _service_url: &str, id: &str, data: &str) -> Result<(), RelayError> {
        self.reaching()?;
        crate::lock(&self.stored).insert(id.to_owned(), data.to_owned());
        Ok(())
    }

    fn wait(&self, _service_url: &str, id: &str) -> Result<(), RelayError> {
        self.reaching()?;
        crate::lock(&self.waited).push(id.to_owned());
        Ok(())
    }
}

/// Una llamada recibida por los servlets del lote remoto en memoria.
pub(crate) enum ReceivedBatchCall {
    /// Lo que llegó a `presign`.
    Presign {
        url: String,
        format: BatchFormat,
        lote_base64: String,
        certs: Vec<Vec<u8>>,
    },
    /// Lo que llegó a `postsign`.
    Postsign {
        url: String,
        format: BatchFormat,
        lote_base64: String,
        certs: Vec<Vec<u8>>,
        tridata: TriphaseData,
    },
}

/// El servidor del servlet doblado que presenta un certificado que no se reconoce.
pub(crate) const UNTRUSTED_SERVLET: &str = "servlet.example";

/// Los servlets del lote remoto en memoria: guardan lo recibido y devuelven lo configurado.
#[derive(Default)]
pub(crate) struct InMemoryBatchServices {
    presign_response: Mutex<Option<Vec<u8>>>,
    postsign_response: Mutex<Option<Vec<u8>>>,
    received: Mutex<Vec<ReceivedBatchCall>>,
    unreachable: bool,
    untrusted_in: Option<BatchSituation>,
    hanging_postsign: Option<HangingPostsign>,
}

struct HangingPostsign {
    reached: Mutex<std::sync::mpsc::Sender<()>>,
    release: Mutex<std::sync::mpsc::Receiver<()>>,
}

/// Los mandos de una postfirma colgada: avisa de que llegó y la suelta cuando se le dice.
pub(crate) struct PostsignHang {
    pub(crate) reached: std::sync::mpsc::Receiver<()>,
    pub(crate) release: std::sync::mpsc::Sender<()>,
}

impl InMemoryBatchServices {
    /// Unos servlets que responden lo dado a cada verbo.
    pub(crate) fn answering(presign: Vec<u8>, postsign: Vec<u8>) -> Self {
        Self {
            presign_response: Mutex::new(Some(presign)),
            postsign_response: Mutex::new(Some(postsign)),
            ..Self::default()
        }
    }

    /// Unos servlets que prefirman y luego no devuelven postfirma ninguna.
    pub(crate) fn only_presigning(presign: Vec<u8>) -> Self {
        Self {
            presign_response: Mutex::new(Some(presign)),
            ..Self::default()
        }
    }

    /// Unos servlets que prefirman y dejan la postfirma colgada hasta que se suelte.
    pub(crate) fn hanging_in_postsign(presign: Vec<u8>) -> (Self, PostsignHang) {
        let (reached, reached_receiver) = std::sync::mpsc::channel();
        let (release_sender, release) = std::sync::mpsc::channel();
        let services = Self {
            presign_response: Mutex::new(Some(presign)),
            hanging_postsign: Some(HangingPostsign {
                reached: Mutex::new(reached),
                release: Mutex::new(release),
            }),
            ..Self::default()
        };
        (
            services,
            PostsignHang {
                reached: reached_receiver,
                release: release_sender,
            },
        )
    }

    /// Unos servlets que nunca responden, como si la sede no tuviera red.
    pub(crate) fn unreachable() -> Self {
        Self {
            unreachable: true,
            ..Self::default()
        }
    }

    /// Unos servlets que prefirman y cuyo postfirmador se cuelga hasta que se suelte y luego no se reconoce.
    pub(crate) fn hanging_then_untrusted_in_postsign(presign: Vec<u8>) -> (Self, PostsignHang) {
        let (services, hang) = Self::hanging_in_postsign(presign);
        (
            Self {
                untrusted_in: Some(BatchSituation::PostsignerUnreachable),
                ..services
            },
            hang,
        )
    }

    /// Unos servlets cuyo prefirmador presenta un certificado TLS que el sistema no reconoce.
    pub(crate) fn untrusted_in_presign() -> Self {
        Self {
            untrusted_in: Some(BatchSituation::PresignerUnreachable),
            ..Self::default()
        }
    }

    /// Unos servlets que prefirman y cuyo postfirmador presenta un certificado que no se reconoce.
    pub(crate) fn untrusted_in_postsign(presign: Vec<u8>) -> Self {
        Self {
            presign_response: Mutex::new(Some(presign)),
            untrusted_in: Some(BatchSituation::PostsignerUnreachable),
            ..Self::default()
        }
    }

    /// Las llamadas recibidas, en el orden en que llegaron.
    pub(crate) fn received(&self) -> std::sync::MutexGuard<'_, Vec<ReceivedBatchCall>> {
        crate::lock(&self.received)
    }

    fn reaching(&self, unreachable: BatchSituation) -> Result<(), BatchError> {
        if self.unreachable {
            return Err(BatchError::new(unreachable, "este servlet no responde"));
        }
        if self.untrusted_in == Some(unreachable) {
            return Err(BatchError::untrusted(
                UNTRUSTED_SERVLET,
                "certificate verify failed",
            ));
        }
        Ok(())
    }
}

impl BatchServices for InMemoryBatchServices {
    fn presign(
        &self,
        url: &str,
        format: BatchFormat,
        lote_base64: &str,
        certs: &[Vec<u8>],
    ) -> Result<Vec<u8>, BatchError> {
        self.reaching(BatchSituation::PresignerUnreachable)?;
        crate::lock(&self.received).push(ReceivedBatchCall::Presign {
            url: url.to_owned(),
            format,
            lote_base64: lote_base64.to_owned(),
            certs: certs.to_vec(),
        });
        crate::lock(&self.presign_response).clone().ok_or_else(|| {
            BatchError::new(
                BatchSituation::InvalidPresignResponse,
                "sin respuesta configurada",
            )
        })
    }

    fn postsign(
        &self,
        url: &str,
        format: BatchFormat,
        lote_base64: &str,
        certs: &[Vec<u8>],
        tridata: &TriphaseData,
    ) -> Result<Vec<u8>, BatchError> {
        if let Some(hanging) = &self.hanging_postsign {
            let _ = crate::lock(&hanging.reached).send(());
            let _ = crate::lock(&hanging.release).recv();
        }
        self.reaching(BatchSituation::PostsignerUnreachable)?;
        crate::lock(&self.received).push(ReceivedBatchCall::Postsign {
            url: url.to_owned(),
            format,
            lote_base64: lote_base64.to_owned(),
            certs: certs.to_vec(),
            tridata: tridata.clone(),
        });
        crate::lock(&self.postsign_response).clone().ok_or_else(|| {
            BatchError::new(
                BatchSituation::InvalidPostsignResponse,
                "sin respuesta configurada",
            )
        })
    }
}

/// El token en memoria del lote: cuenta los secretos y los intentos de firma, y guarda lo que firmó.
#[derive(Default)]
pub(crate) struct InMemoryTokenSigning {
    secrets_asked: Mutex<usize>,
    attempts: Mutex<usize>,
    signed: Mutex<Vec<(String, Vec<u8>)>>,
    refusing: Option<SigningRefusal>,
    sha1_allowed: bool,
}

impl InMemoryTokenSigning {
    /// Un token que niega toda firma con esa negativa ya traducida.
    pub(crate) fn refusing(refusal: SigningRefusal) -> Self {
        Self {
            refusing: Some(refusal),
            ..Self::default()
        }
    }

    /// Un token al lado de una persona que permite SHA-1.
    pub(crate) fn allowing_sha1() -> Self {
        Self {
            sha1_allowed: true,
            ..Self::default()
        }
    }

    /// Cuántas veces se le ha pedido el secreto.
    pub(crate) fn secrets_asked(&self) -> usize {
        *crate::lock(&self.secrets_asked)
    }

    /// Cuántas veces se le ha pedido firmar, con o sin éxito.
    pub(crate) fn signing_attempts(&self) -> usize {
        *crate::lock(&self.attempts)
    }

    /// El algoritmo y los bytes de cada firma, en el orden en que se pidieron.
    pub(crate) fn signed(&self) -> Vec<(String, Vec<u8>)> {
        crate::lock(&self.signed).clone()
    }
}

impl Neighbours for InMemoryTokenSigning {
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError> {
        unreachable!("las pruebas del lote remoto no listan certificados por este puerto")
    }

    fn rows_of(&self, _found: Vec<TokenCertificate>) -> Vec<ListedCertificate> {
        unreachable!("las pruebas del lote remoto no piden filas de certificados")
    }

    fn discovered_module(&self, _library: &str) -> Option<PathBuf> {
        unreachable!("las pruebas del lote remoto no acotan por módulo PKCS#11")
    }

    fn usable<'a>(
        &self,
        _found: &'a [TokenCertificate],
        _handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError> {
        unreachable!("las pruebas del lote remoto no resuelven asas de certificado")
    }

    fn automatic_selection_honoured(&self) -> bool {
        unreachable!("las pruebas del lote remoto no preguntan por la selección automática")
    }

    fn site_default(&self) -> Option<SiteDefaultCertificate> {
        None
    }

    fn save_site_default(&self, _chosen: Option<&TokenCertificate>) {
        unreachable!("las pruebas del lote remoto no guardan el certificado por defecto")
    }

    fn sha1_allowed(&self) -> bool {
        self.sha1_allowed
    }

    fn open_unrecorded(&self, _path: PathBuf) -> String {
        unreachable!("las pruebas del lote remoto no apuntan documentos de paso")
    }

    fn begin(&self, _request: SiteSigningRequest<'_>) -> Result<StoreSecret, SigningRefusal> {
        unreachable!("las pruebas del lote remoto no abren el ciclo de la firma de sede")
    }

    fn sign_on_token(&self, _secret: &ProtectedSecret) -> Result<(), SigningRefusal> {
        unreachable!("las pruebas del lote remoto no firman por el ciclo de la firma de sede")
    }

    fn finish(&self) -> Result<SiteSignature, SigningRefusal> {
        unreachable!("las pruebas del lote remoto no cierran el ciclo de la firma de sede")
    }

    fn the_pdf_password(&self, _after_a_wrong_one: bool) -> Option<String> {
        unreachable!("las pruebas del lote remoto no piden la contraseña del PDF")
    }

    fn secret_of(&self, _certificate: &TokenCertificate) -> Result<StoreSecret, SigningRefusal> {
        *crate::lock(&self.secrets_asked) += 1;
        match &self.refusing {
            Some(refusal) => Err(refusal.clone()),
            None => Ok(StoreSecret::TypedOnScreen),
        }
    }

    fn sign(
        &self,
        _certificate: &TokenCertificate,
        _secret: &ProtectedSecret,
        algorithm: &str,
        data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal> {
        *crate::lock(&self.attempts) += 1;
        if let Some(refusal) = &self.refusing {
            return Err(refusal.clone());
        }
        crate::lock(&self.signed).push((algorithm.to_owned(), data.to_vec()));
        Ok([b"PK1:".as_slice(), data].concat())
    }
}

/// Los certificados de la persona tal como los ve un trámite: los dados, con sus asas ya acuñadas.
pub(crate) struct Directory<'a> {
    pub(crate) certificates: Vec<TokenCertificate>,
    pub(crate) listed: &'a ListedCertificates,
    pub(crate) memory: &'a dyn CertificateMemory,
}

impl Neighbours for Directory<'_> {
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError> {
        Ok(self.certificates.clone())
    }

    fn rows_of(&self, found: Vec<TokenCertificate>) -> Vec<ListedCertificate> {
        crate::identity::application::certificates::rows_of(
            found,
            Path::new("/no/hay/instalados"),
            self.listed,
            &ListedCertificates::new(),
            self.memory,
        )
    }

    fn discovered_module(&self, library: &str) -> Option<PathBuf> {
        self.certificates
            .iter()
            .map(|certificate| certificate.reference().module())
            .find(|module| *module == Path::new(library))
            .map(Path::to_path_buf)
    }

    fn usable<'a>(
        &self,
        found: &'a [TokenCertificate],
        handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError> {
        crate::identity::application::certificates::usable_certificate(
            found,
            &[],
            handle,
            self.listed,
        )
    }

    fn automatic_selection_honoured(&self) -> bool {
        false
    }

    fn site_default(&self) -> Option<SiteDefaultCertificate> {
        self.memory.site_default_certificate()
    }

    fn save_site_default(&self, chosen: Option<&TokenCertificate>) {
        let _ = match chosen {
            Some(certificate) => self.memory.remember_the_site_default(certificate),
            None => self.memory.forget_the_site_default(),
        };
    }

    fn sha1_allowed(&self) -> bool {
        false
    }

    fn open_unrecorded(&self, _path: PathBuf) -> String {
        unreachable!("las pruebas de filtrado y de sesión no apuntan documentos de paso")
    }

    fn begin(&self, _request: SiteSigningRequest<'_>) -> Result<StoreSecret, SigningRefusal> {
        unreachable!("las pruebas de filtrado y de sesión no abren el ciclo de la firma de sede")
    }

    fn sign_on_token(&self, _secret: &ProtectedSecret) -> Result<(), SigningRefusal> {
        unreachable!("las pruebas de filtrado y de sesión no firman por el ciclo de sede")
    }

    fn finish(&self) -> Result<SiteSignature, SigningRefusal> {
        unreachable!("las pruebas de filtrado y de sesión no cierran el ciclo de sede")
    }

    fn the_pdf_password(&self, _after_a_wrong_one: bool) -> Option<String> {
        unreachable!("las pruebas de filtrado y de sesión no piden la contraseña del PDF")
    }

    fn secret_of(&self, _certificate: &TokenCertificate) -> Result<StoreSecret, SigningRefusal> {
        unreachable!("las pruebas de filtrado y de sesión no piden el secreto del lote remoto")
    }

    fn sign(
        &self,
        _certificate: &TokenCertificate,
        _secret: &ProtectedSecret,
        _algorithm: &str,
        _data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal> {
        unreachable!("las pruebas de filtrado y de sesión no firman por el lote remoto")
    }
}

/// El origen de datos que nunca baja nada: el `dat` de la grada A viene siempre en la URL.
struct NoDownloads;

impl DataSource for NoDownloads {
    fn download(&self, _url: &str) -> Result<Vec<u8>, DownloadError> {
        panic!("ninguna prueba de la grada A baja nada de la red")
    }
}

/// La lectura de la operación sin descargas.
pub fn read_operation(
    url: &crate::site::domain::protocol::AfirmaUrl,
) -> Result<SiteOperation, Refusal> {
    crate::site::domain::protocol::read_operation(url, &NoDownloads)
}

/// El validador al que no se llega a preguntar porque la sede no pidió `checkSignatures`.
pub struct NotAsked;

impl ValidationEngine for NotAsked {
    fn verdict_of(
        &self,
        _document_b64: &str,
        _format: Format,
    ) -> Result<SignatureVerdict, BridgeError> {
        panic!("sin checkSignatures el tramite no pregunta por las firmas previas")
    }
}

/// El validador de firmas doblado: contesta lo que se le diga y apunta lo que le preguntaron.
pub struct AValidator {
    asked: Mutex<Vec<String>>,
    verdict: Result<SignatureVerdict, ()>,
}

impl AValidator {
    /// El validador que siempre contesta el mismo veredicto.
    pub fn saying(verdict: SignatureVerdict) -> Self {
        Self {
            asked: Mutex::new(Vec::new()),
            verdict: Ok(verdict),
        }
    }

    /// El validador que no llega a dar veredicto porque el puente falla.
    pub fn that_breaks() -> Self {
        Self {
            asked: Mutex::new(Vec::new()),
            verdict: Err(()),
        }
    }

    /// Los documentos en Base64 por los que se preguntó, en orden.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("el candado").clone()
    }
}

impl ValidationEngine for AValidator {
    fn verdict_of(
        &self,
        document_b64: &str,
        _format: Format,
    ) -> Result<SignatureVerdict, BridgeError> {
        self.asked
            .lock()
            .expect("el candado")
            .push(document_b64.to_owned());
        self.verdict
            .clone()
            .map_err(|()| BridgeError::Failed("el validador no arranca".to_owned()))
    }
}

/// El runtime de la prueba en curso o, si corre fuera de uno, uno compartido de fondo.
pub fn a_runtime() -> tokio::runtime::Handle {
    static BACKGROUND: std::sync::LazyLock<tokio::runtime::Runtime> =
        std::sync::LazyLock::new(|| {
            tokio::runtime::Runtime::new().expect("el runtime de fondo de las pruebas arranca")
        });
    tokio::runtime::Handle::try_current().unwrap_or_else(|_| BACKGROUND.handle().clone())
}

mod triphase_server;
pub(crate) use triphase_server::InMemoryTriphaseServer;
