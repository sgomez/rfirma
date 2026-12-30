//! Puertos del contexto de sede: transporte, confianza, CA local, servlets del servidor intermedio y del lote remoto (`BatchServices`), los motores del puente y `Neighbours`, lo que el trámite pide a los vecinos (ADR-0017).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::crossing::Failure;
use crate::identity::domain::algorithm::Digest;
use crate::identity::domain::certificate::{ListedCertificate, TokenCertificate};
use crate::identity::domain::error::TokenError;
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::signing::domain::bridge::{
    BridgeError, Format, SignatureOperation, SignatureVerdict, XadesVariant,
};
use crate::site::domain::batch::{BatchFormat, TriphaseData};
use crate::site::domain::batch_error::BatchError;
use crate::site::domain::channel::{ChannelDuty, ChannelError, ChannelLocation, OpenChannel};
use crate::site::domain::connection_signs::{ConnectionId, ConnectionSign};
use crate::site::domain::local_ca::LocalCa;
use crate::site::domain::protocol::{
    AfirmaUrl, AskedAlgorithm, RequestedFormat, SafCode, SignatureRound, XadesEnvelope,
};
use crate::site::domain::relay_error::RelayError;
use crate::site::domain::signing::{SigningRefusal, SiteSignature};
use crate::site::domain::site_origin::SiteOrigin;
use crate::site::domain::tls_error::TlsError;
use crate::site::domain::triphase_server::TriphaseServerError;
use crate::site::domain::trust_error::TrustError;

impl From<SignatureRound> for SignatureOperation {
    fn from(round: SignatureRound) -> Self {
        match round {
            SignatureRound::First => Self::Sign,
            SignatureRound::Again => Self::Cosign,
            SignatureRound::Counter { .. } => Self::Countersign,
        }
    }
}

impl From<RequestedFormat> for Format {
    fn from(requested: RequestedFormat) -> Self {
        match requested {
            RequestedFormat::Pades => Self::Pades,
            RequestedFormat::Cades => Self::Cades,
            RequestedFormat::CadesAsicS => Self::CadesAsicS,
            RequestedFormat::Cms => Self::Cms,
            RequestedFormat::Xades(XadesEnvelope::Detached) => Self::Xades(XadesVariant::Detached),
            RequestedFormat::Xades(XadesEnvelope::Enveloping) => {
                Self::Xades(XadesVariant::Enveloping)
            }
            RequestedFormat::Xades(XadesEnvelope::Enveloped) => {
                Self::Xades(XadesVariant::Enveloped)
            }
            RequestedFormat::Xades(XadesEnvelope::AsicS) => Self::Xades(XadesVariant::AsicS),
            RequestedFormat::FacturaE => Self::FacturaE,
            RequestedFormat::Pkcs1 => Self::Pkcs1,
        }
    }
}

/// Asa de respuesta única para contestar a la sede y cerrar el canal.
pub struct ReplyHandle(Box<dyn FnOnce(String) -> Acknowledgement + Send>);

impl ReplyHandle {
    /// Crea un asa con la función de entrega dada.
    pub fn of(deliver: impl FnOnce(String) -> Acknowledgement + Send + 'static) -> Self {
        Self(Box::new(deliver))
    }

    /// Contesta a la sede, consume el asa y devuelve el acuse de que ha salido por el canal.
    pub fn answer(self, text: String) -> Acknowledgement {
        (self.0)(text)
    }
}

/// Acuse de que una respuesta ha salido de verdad por el canal, cumplido por quien la entrega.
pub struct Acknowledgement(std::sync::mpsc::Receiver<()>);

impl Acknowledgement {
    /// Un acuse y quien lo cumple, para el transporte que entrega la respuesta más tarde.
    pub fn pair() -> (Acknowledged, Self) {
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        (Acknowledged(sender), Self(receiver))
    }

    /// Un acuse ya cumplido, para el transporte cuya entrega es síncrona.
    pub fn immediate() -> Self {
        let (fulfilled, acknowledgement) = Self::pair();
        fulfilled.fulfil();
        acknowledgement
    }

    /// Un acuse que no se cumplirá nunca, para la entrega que ya se sabe fallida.
    pub fn never() -> Self {
        Self::pair().1
    }

    /// Espera el acuse hasta el tope dado; `true` si se cumplió a tiempo.
    pub fn wait(&self, timeout: std::time::Duration) -> bool {
        self.0.recv_timeout(timeout).is_ok()
    }
}

/// La otra mitad del acuse: quien lo cumple cuando la respuesta ha salido de verdad.
pub struct Acknowledged(std::sync::mpsc::SyncSender<()>);

impl Acknowledged {
    /// Cumple el acuse.
    pub fn fulfil(self) {
        let _ = self.0.send(());
    }
}

impl std::fmt::Debug for ReplyHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReplyHandle")
    }
}

/// Receptor de operaciones entrantes y notificación de llegada del navegador.
#[derive(Clone)]
pub struct Inbox {
    arrived: Arc<dyn Fn() + Send + Sync>,
    operations: Arc<dyn Fn(AfirmaUrl, SiteOrigin, ReplyHandle) + Send + Sync>,
    already_arrived: Arc<std::sync::atomic::AtomicBool>,
    first_client_left: Arc<dyn Fn() + Send + Sync>,
    channel_went_idle: Arc<dyn Fn() + Send + Sync>,
    site_called_again: Arc<dyn Fn() + Send + Sync>,
    connection_gave: Arc<dyn Fn(ConnectionId, ConnectionSign) + Send + Sync>,
}

impl Inbox {
    /// Crea un buzón con los manejadores de llegada y de operaciones.
    pub fn of(
        arrived: impl Fn() + Send + Sync + 'static,
        operations: impl Fn(AfirmaUrl, SiteOrigin, ReplyHandle) + Send + Sync + 'static,
    ) -> Self {
        Self {
            arrived: Arc::new(arrived),
            operations: Arc::new(operations),
            already_arrived: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            first_client_left: Arc::new(|| {}),
            channel_went_idle: Arc::new(|| {}),
            site_called_again: Arc::new(|| {}),
            connection_gave: Arc::new(|_, _| {}),
        }
    }

    /// El mismo buzón, avisando cuando se vaya el primer cliente del WebSocket.
    pub fn when_the_first_client_leaves(self, left: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            first_client_left: Arc::new(left),
            ..self
        }
    }

    /// Notifica que se ha ido el primer cliente del WebSocket.
    pub fn first_client_left(&self) {
        (self.first_client_left)();
    }

    /// El mismo buzón, avisando cuando el canal `service` venza sin órdenes.
    pub fn when_the_channel_idles(self, idled: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            channel_went_idle: Arc::new(idled),
            ..self
        }
    }

    /// Notifica que el canal `service` ha vencido sin órdenes.
    pub fn channel_went_idle(&self) {
        (self.channel_went_idle)();
    }

    /// El mismo buzón, avisando de cada mensaje admitido por el WebSocket con una operación en vuelo.
    pub fn when_the_site_calls_again(self, called: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            site_called_again: Arc::new(called),
            ..self
        }
    }

    /// Notifica un mensaje admitido por el WebSocket con una operación en vuelo.
    pub fn site_called_again(&self) {
        (self.site_called_again)();
    }

    /// El mismo buzón, avisando de cómo queda cada conexión del WebSocket que no trae petición.
    pub fn when_a_connection_gives_a_sign(
        self,
        gave: impl Fn(ConnectionId, ConnectionSign) + Send + Sync + 'static,
    ) -> Self {
        Self {
            connection_gave: Arc::new(gave),
            ..self
        }
    }

    /// Notifica cómo ha quedado una conexión del WebSocket que no ha traído petición.
    pub fn connection_gave(&self, connection: ConnectionId, sign: ConnectionSign) {
        (self.connection_gave)(connection, sign);
    }

    /// Crea un buzón que solo atiende operaciones (para pruebas y servidor intermedio).
    pub fn for_operations(
        operations: impl Fn(AfirmaUrl, SiteOrigin, ReplyHandle) + Send + Sync + 'static,
    ) -> Self {
        Self::of(|| {}, operations)
    }

    /// Notifica que el navegador ha llegado al canal.
    pub fn arrived(&self) {
        if !self
            .already_arrived
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            (self.arrived)();
        }
    }

    /// Entrega una operación recibida por el canal, con el origen de la conexión que la trajo.
    pub fn deliver(&self, url: AfirmaUrl, origin: SiteOrigin, reply: ReplyHandle) {
        (self.operations)(url, origin, reply);
    }
}

/// Puerto de transporte para abrir canales de comunicación.
pub trait Transport {
    /// Abre un canal en la ubicación indicada para el cometido especificado.
    fn open(
        &self,
        location: &ChannelLocation,
        duty: ChannelDuty,
    ) -> Result<OpenChannel, ChannelError>;
}

impl<F> Transport for F
where
    F: Fn(&ChannelLocation, ChannelDuty) -> Result<OpenChannel, ChannelError>,
{
    fn open(
        &self,
        location: &ChannelLocation,
        duty: ChannelDuty,
    ) -> Result<OpenChannel, ChannelError> {
        self(location, duty)
    }
}

/// Referencia al transporte para los casos de uso.
pub type ChannelTransport<'a> =
    &'a dyn Fn(&ChannelLocation, ChannelDuty) -> Result<OpenChannel, ChannelError>;

/// Puerto de interacción con los almacenes NSS (ADR-0005).
pub trait TrustStores {
    /// Instala el certificado en el almacén de perfil indicado con permisos de confianza TLS.
    fn install(
        &self,
        profile: &Path,
        certificate_der: &[u8],
        nickname: &str,
    ) -> Result<(), TrustError>;

    /// Obtiene los bits de confianza TLS configurados para el certificado en el almacén.
    fn trust_of(&self, profile: &Path, certificate_der: &[u8]) -> Result<Option<u32>, TrustError>;

    /// Retira el certificado del almacén de perfil indicado, localizándolo por huella.
    fn withdraw(&self, profile: &Path, certificate_der: &[u8]) -> Result<(), TrustError>;

    /// Los certificados del perfil, en DER, cuyo sujeto es exactamente `CN=rFirma CA local`; no escribe.
    fn local_cas(&self, profile: &Path) -> Result<Vec<Vec<u8>>, TrustError>;
}

/// Puerto de salida hacia los servlets del servidor intermedio: recuperar, almacenar y esperar.
pub trait Servlets {
    /// Recupera los datos guardados bajo el identificador dado.
    fn retrieve(&self, service_url: &str, id: &str) -> Result<String, RelayError>;

    /// Almacena datos bajo el identificador dado.
    fn store(&self, service_url: &str, id: &str, data: &str) -> Result<(), RelayError>;

    /// Envía una señal de espera activa bajo el identificador dado (`requestWait` del original).
    fn wait(&self, service_url: &str, id: &str) -> Result<(), RelayError>;
}

/// Puerto de salida hacia los dos servlets del lote remoto: prefirma y postfirma (`BatchSigner`,
/// 1.9.2).
pub trait BatchServices {
    /// Prefirma el lote: manda el lote y la cadena de certificados, y recibe la respuesta cruda.
    fn presign(
        &self,
        url: &str,
        format: BatchFormat,
        lote_base64: &str,
        certs: &[Vec<u8>],
    ) -> Result<Vec<u8>, BatchError>;

    /// Postfirma el lote: manda el lote, la cadena de certificados y el `TriphaseData` con los
    /// `PK1` ya calculados, y recibe la respuesta cruda.
    fn postsign(
        &self,
        url: &str,
        format: BatchFormat,
        lote_base64: &str,
        certs: &[Vec<u8>],
        tridata: &TriphaseData,
    ) -> Result<Vec<u8>, BatchError>;
}

/// Puerto de salida hacia el servidor trifásico que la sede nombra en `serverUrl`.
pub trait TriphaseServer {
    /// Manda el formulario por `POST` y devuelve el cuerpo crudo de la respuesta.
    fn post(
        &self,
        server_url: &str,
        form: &[(&'static str, String)],
    ) -> Result<Vec<u8>, TriphaseServerError>;
}

/// Las dos ranuras de la CA local: la que sirve y la siguiente del solape (ADR-0005).
pub trait LocalCaSlots {
    /// La CA local que sirve, si la hay.
    fn serving(&self) -> Result<Option<LocalCa>, TlsError>;

    /// Guarda la CA local que sirve sustituyendo la anterior.
    fn write_serving(&self, ca: &LocalCa) -> Result<(), TlsError>;

    /// La CA local siguiente, si la hay.
    fn next(&self) -> Result<Option<LocalCa>, TlsError>;

    /// Guarda la CA local siguiente sin tocar la que sirve.
    fn write_next(&self, ca: &LocalCa) -> Result<(), TlsError>;

    /// Promueve la siguiente a la que sirve y vacía su ranura.
    fn promote_next(&self) -> Result<Option<LocalCa>, TlsError>;

    /// Vacía la ranura de la siguiente.
    fn forget_next(&self) -> Result<(), TlsError>;

    /// Vacía la ranura de la que sirve.
    fn forget_serving(&self) -> Result<(), TlsError>;
}

/// El motor de filtros que presta el puente: qué certificados cumplen la expresión de la sede.
pub trait FilterEngine {
    /// Devuelve los índices de los certificados que cumplen los criterios.
    fn select(
        &self,
        filter_properties: &str,
        certificates_b64: &str,
    ) -> Result<Vec<usize>, BridgeError>;
}

/// El expansor de la política de firma declarada por la sede, que también presta el puente.
pub trait PolicyEngine {
    /// Expande las propiedades de política de firma en formato Java Properties.
    fn expand(
        &self,
        extra_params: &str,
        format: &str,
        signed_data_length: usize,
    ) -> Result<String, BridgeError>;
}

/// El validador de firmas del original, que también presta el puente.
pub trait ValidationEngine {
    /// Veredicto sobre las firmas que ya trae el documento.
    fn verdict_of(
        &self,
        document_b64: &str,
        format: Format,
    ) -> Result<SignatureVerdict, BridgeError>;
}

/// El acceso a disco del trámite: la carpeta de paso del documento de la sede (ADR-0016) y las
/// rutas que la persona elige por el diálogo del portal al guardar o cargar (ADR-0011).
pub trait Scratch {
    /// Se asegura de que la carpeta de paso existe.
    fn make_the_folder(&self, folder: &Path) -> Result<(), String>;

    /// Deja los bytes del documento en esa ruta.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), String>;

    /// Lee los bytes de esa ruta.
    fn read(&self, path: &Path) -> Result<Vec<u8>, String>;

    /// Borra el fichero de paso, y calla si ya no estaba.
    fn erase(&self, path: &Path);
}

/// Lo que el trámite pide firmar: el documento por su asa, el certificado ya cribado y lo que declaró la sede.
#[derive(Clone, Copy, Debug)]
pub struct SiteSigningRequest<'a> {
    /// El asa del documento de paso.
    pub document: &'a str,
    /// El certificado que la persona eligió y la sede acepta.
    pub certificate: &'a TokenCertificate,
    /// El formato de firma que pidió la sede.
    pub format: Format,
    /// La huella que pidió la sede, todavía sin componer con la clave del certificado.
    pub algorithm: AskedAlgorithm,
    /// Qué pidió hacer la sede con el documento.
    pub operation: SignatureOperation,
    /// Los parámetros de la sede, ya expandidos.
    pub from_the_site: &'a BTreeMap<String, String>,
    /// Si la sede consintió cofirmar sobre firmas que no se reconocen.
    pub allow_unregistered_signatures: bool,
}

/// Lo que el trámite pide a los tres contextos vecinos, servido por un solo adaptador (ADR-0017).
pub trait Neighbours {
    /// Los certificados de todos los almacenes, o por qué ninguno se ha podido abrir.
    fn listed(&self) -> Result<Vec<TokenCertificate>, TokenError>;

    /// Las filas con su asa acuñada y el recordado marcado, para la ventana.
    fn rows_of(&self, found: Vec<TokenCertificate>) -> Vec<ListedCertificate>;

    /// El módulo PKCS#11 ya descubierto que es la biblioteca que nombra la sede, si lo hay.
    fn discovered_module(&self, library: &str) -> Option<PathBuf>;

    /// El certificado de la última búsqueda tras el asa, si sigue en el token y está vigente.
    fn usable<'a>(
        &self,
        found: &'a [TokenCertificate],
        handle: &str,
    ) -> Result<&'a TokenCertificate, TokenError>;

    /// Si la persona deja que la sede elija sola el único candidato (ADR-0032).
    fn automatic_selection_honoured(&self) -> bool;

    /// El certificado por defecto en las sedes, si la persona ha puesto uno.
    fn site_default(&self) -> Option<SiteDefaultCertificate>;

    /// Pone ese certificado por defecto en las sedes, o quita el que hubiera; un fallo al escribir no detiene el trámite.
    fn save_site_default(&self, chosen: Option<&TokenCertificate>);

    /// Si la persona permite firmar con SHA-1 fuera de XML.
    fn sha1_allowed(&self) -> bool;

    /// Apunta el documento de paso y devuelve el asa con la que la ventana lo pide.
    fn open_unrecorded(&self, path: PathBuf) -> String;

    /// Abre el ciclo de la firma de sede y dice cómo se pide el secreto.
    fn begin(&self, request: SiteSigningRequest<'_>) -> Result<StoreSecret, SigningRefusal>;

    /// Firma el `PRE` abierto por `begin` con un secreto ya conocido, sin volver a pedirlo.
    fn sign_on_token(&self, secret: &ProtectedSecret) -> Result<(), SigningRefusal>;

    /// Cierra el ciclo en memoria: el PDF firmado y el DER del firmante, sin escribir nada.
    fn finish(&self) -> Result<SiteSignature, SigningRefusal>;

    /// Pide a la persona la contraseña del PDF cifrado; `None` si no la da.
    fn the_pdf_password(&self, after_a_wrong_one: bool) -> Option<String>;

    /// Cómo se pide el secreto del certificado, una sola vez para todas las firmas del lote remoto.
    fn secret_of(&self, certificate: &TokenCertificate) -> Result<StoreSecret, SigningRefusal>;

    /// Firma esos bytes con el algoritmo de la sede y el secreto ya abierto, sin puente (ADR-0001).
    fn sign(
        &self,
        certificate: &TokenCertificate,
        secret: &ProtectedSecret,
        algorithm: &str,
        data: &[u8],
    ) -> Result<Vec<u8>, SigningRefusal>;
}

/// La huella de identidad que corresponde a la que pide la sede.
pub fn digest_of(asked: AskedAlgorithm) -> Digest {
    match asked {
        AskedAlgorithm::Sha1 => Digest::Sha1,
        AskedAlgorithm::Sha256 => Digest::Sha256,
        AskedAlgorithm::Sha384 => Digest::Sha384,
        AskedAlgorithm::Sha512 => Digest::Sha512,
    }
}

/// Lo que la sede y la ventana reciben de un fallo, tal como lo decidió quien lo tradujo.
pub fn signing_refusal_of((told, code): (Failure, SafCode)) -> SigningRefusal {
    SigningRefusal {
        code,
        situation: told.situation,
        detail: told.detail,
        attempts_left: told.attempts_left,
    }
}

#[cfg(test)]
mod tests;
