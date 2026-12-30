//! Certificados leídos del token PKCS#11, su clasificación y `ListedCertificate`, la fila con su asa (ADR-0010).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use openssl::bn::BigNum;
use serde::{Deserialize, Serialize};
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::der::{Decode, Encode};
use x509_cert::ext::pkix::{BasicConstraints, KeyUsage};
use x509_cert::Certificate;

use crate::identity::domain::algorithm::KeyKind;
use crate::identity::domain::browsers::{owner_if_still_known, NssOwner};
use crate::identity::domain::store::{is_a_card_key_provider, Store, StoreClass};

const RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";
const EC_PUBLIC_KEY: &str = "1.2.840.10045.2.1";
const COMMON_NAME: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.3");
const COUNTRY: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.6");
const ORGANIZATION: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.10");
const ORGANIZATIONAL_UNIT: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.11");

/// Coordenadas de persistencia para reencontrar un certificado en el almacén (ADR-0010).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertificateRef {
    module: PathBuf,
    token_label: String,
    label: String,
    /// CKA_ID del certificado en el token.
    #[serde(default)]
    cka_id: Option<Vec<u8>>,
    /// Parámetros de inicialización requeridos por el módulo.
    #[serde(default)]
    init_args: Option<String>,
    /// El proveedor que guarda la clave, en el Almacén de Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_provider: Option<String>,
    /// El dueño de su almacén NSS, según el descubrimiento.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "owner_if_still_known"
    )]
    owner: Option<NssOwner>,
}

impl CertificateRef {
    /// Construye una referencia a partir del almacén y sus coordenadas identificadoras.
    pub fn new(
        store: impl Into<Store>,
        token_label: impl Into<String>,
        label: impl Into<String>,
        cka_id: impl Into<Option<Vec<u8>>>,
    ) -> Self {
        let store = store.into();
        Self {
            module: store.path().to_path_buf(),
            token_label: token_label.into(),
            label: label.into(),
            cka_id: cka_id.into(),
            init_args: store.init_args().map(str::to_owned),
            key_provider: None,
            owner: store.owner(),
        }
    }

    /// La misma referencia, con el proveedor que guarda su clave, leído sin abrirla.
    pub fn with_key_provider(mut self, provider: impl Into<String>) -> Self {
        self.key_provider = Some(provider.into());
        self
    }

    /// La misma referencia sin la etiqueta, que puede nombrar al titular, si el `CKA_ID` basta para reencontrarlo (ADR-0010).
    pub fn without_its_label(mut self) -> Self {
        if self.cka_id.is_some() {
            self.label.clear();
        }
        self
    }

    /// El proveedor que guarda su clave, si su almacén lo dice.
    pub fn key_provider(&self) -> Option<&str> {
        self.key_provider.as_deref()
    }

    /// La clase de su copia: la de su almacén, salvo en Windows con la clave en una tarjeta (ADR-0035).
    pub fn class_under(&self, installed_dir: &Path) -> StoreClass {
        match self.store().class_under(installed_dir) {
            StoreClass::Windows if self.key_provider().is_some_and(is_a_card_key_provider) => {
                StoreClass::Card
            }
            class => class,
        }
    }

    /// El dueño de su almacén NSS, si el descubrimiento lo conocía.
    pub fn owner(&self) -> Option<NssOwner> {
        self.owner
    }

    /// Almacén PKCS#11 de procedencia.
    pub fn store(&self) -> Store {
        Store::with_init_args(&self.module, self.init_args.clone()).owned_by(self.owner)
    }

    /// Ruta del módulo PKCS#11 que lo sirve.
    pub fn module(&self) -> &Path {
        &self.module
    }

    /// Etiqueta del token dentro del módulo.
    pub fn token_label(&self) -> &str {
        &self.token_label
    }

    /// CKA_LABEL del certificado dentro del token.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// CKA_ID del objeto en el token.
    pub fn cka_id(&self) -> Option<&[u8]> {
        self.cka_id.as_deref()
    }

    /// Comprueba si dos referencias identifican al mismo certificado.
    pub fn is_the_same_as(&self, other: &Self) -> bool {
        self.module == other.module
            && self.token_label == other.token_label
            && self.has_the_label_of(other)
            && agree(self.cka_id.as_deref(), other.cka_id.as_deref())
            && agree(self.init_args.as_deref(), other.init_args.as_deref())
    }

    /// Si es la referencia de alguno de esos certificados.
    pub fn is_among(&self, certificates: &[TokenCertificate]) -> bool {
        certificates
            .iter()
            .any(|one| self.is_the_same_as(one.reference()))
    }

    fn has_the_label_of(&self, other: &Self) -> bool {
        let told_apart_by_id = self.cka_id.is_some() && other.cka_id.is_some();
        let unlabelled = self.label.is_empty() || other.label.is_empty();
        self.label == other.label || (unlabelled && told_apart_by_id)
    }
}

fn agree<T: PartialEq + ?Sized>(one: Option<&T>, other: Option<&T>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => one == other,
        _ => true,
    }
}

/// Estado de validez temporal o revocación del certificado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CertificateStatus {
    /// En vigor temporalmente.
    Valid { not_after: u64 },
    /// Certificado caducado.
    Expired { not_after: u64 },
    /// Certificado aún no válido.
    NotYetValid { not_before: u64 },
    /// Certificado revocado.
    Revoked { reason: String },
    /// Certificado con formato no analizable.
    Unreadable { detail: String },
}

impl CertificateStatus {
    /// Indica si el certificado es apto para firmar.
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Valid { .. })
    }
}

/// Certificado extraído del token junto con sus coordenadas persistibles.
#[derive(Clone, Debug)]
pub struct TokenCertificate {
    reference: CertificateRef,
    der: Vec<u8>,
    issuers: Vec<Vec<u8>>,
    stands_in_for: Vec<PathBuf>,
}

impl TokenCertificate {
    /// Construye una instancia a partir de la referencia y el contenido DER.
    pub fn new(reference: CertificateRef, der: Vec<u8>) -> Self {
        Self {
            reference,
            der,
            issuers: Vec::new(),
            stands_in_for: Vec::new(),
        }
    }

    /// El mismo certificado, en lugar de los de los módulos `modules`, que se han saltado la ranura de su tarjeta.
    pub fn standing_in_for(mut self, modules: Vec<PathBuf>) -> Self {
        self.stands_in_for = modules;
        self
    }

    /// Si lo sirve `module`: es su módulo, o está en lugar de lo que ese módulo habría leído de su tarjeta.
    pub fn is_served_by(&self, module: &Path) -> bool {
        self.reference.module() == module || self.stands_in_for.iter().any(|other| other == module)
    }

    /// El mismo certificado acompañado de los emisores que completan su cadena.
    pub fn with_its_issuers(mut self, issuers: Vec<Vec<u8>>) -> Self {
        self.issuers = issuers;
        self
    }

    /// La cadena de certificación que viaja al puente: el firmante y detrás sus emisores.
    pub fn chain(&self) -> Vec<Vec<u8>> {
        std::iter::once(self.der.clone())
            .chain(self.issuers.iter().cloned())
            .collect()
    }

    /// Coordenadas persistibles del certificado.
    pub fn reference(&self) -> &CertificateRef {
        &self.reference
    }

    /// Contenido en formato DER.
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// Titular del certificado (ADR-0010).
    pub fn subject(&self) -> Option<String> {
        Certificate::from_der(&self.der)
            .ok()
            .map(|certificate| certificate.tbs_certificate().subject().to_string())
    }

    /// Autoridad emisora del certificado.
    pub fn issuer(&self) -> Option<String> {
        Certificate::from_der(&self.der)
            .ok()
            .map(|certificate| certificate.tbs_certificate().issuer().to_string())
    }

    /// El `organizationIdentifier` (RDN 2.5.4.97) del subject, leído del DER y no del `Display`.
    pub fn organization_identifier(&self) -> Option<String> {
        const ORGANIZATION_IDENTIFIER: x509_cert::der::asn1::ObjectIdentifier =
            x509_cert::der::asn1::ObjectIdentifier::new_unwrap("2.5.4.97");
        self.subject_attribute(ORGANIZATION_IDENTIFIER)
    }

    /// El `organizationName` (RDN 2.5.4.10) del subject, leído del DER y no del `Display`.
    pub fn organization_name(&self) -> Option<String> {
        const ORGANIZATION_NAME: x509_cert::der::asn1::ObjectIdentifier =
            x509_cert::der::asn1::ObjectIdentifier::new_unwrap("2.5.4.10");
        self.subject_attribute(ORGANIZATION_NAME)
    }

    /// Un atributo del subject por su OID, leído del DER y no del `Display`.
    fn subject_attribute(&self, oid: x509_cert::der::asn1::ObjectIdentifier) -> Option<String> {
        let certificate = Certificate::from_der(&self.der).ok()?;
        let value: x509_cert::ext::pkix::name::DirectoryString =
            certificate.tbs_certificate().subject().by_oid(oid).ok()??;
        Some(value.value().into_owned())
    }

    /// Número de serie del certificado, en base diez, como lo escribe `BigInteger::toString` en el puente.
    pub fn serial_number(&self) -> Option<String> {
        let certificate = Certificate::from_der(&self.der).ok()?;
        let bytes = certificate.tbs_certificate().serial_number().as_bytes();
        BigNum::from_slice(bytes)
            .ok()?
            .to_dec_str()
            .ok()
            .map(|s| s.to_string())
    }

    /// Desde cuándo y hasta cuándo está en vigor, si el DER se sabe leer.
    pub fn validity(&self) -> Option<(SystemTime, SystemTime)> {
        let certificate = Certificate::from_der(&self.der).ok()?;
        let validity = certificate.tbs_certificate().validity();
        Some((
            UNIX_EPOCH + validity.not_before.to_unix_duration(),
            UNIX_EPOCH + validity.not_after.to_unix_duration(),
        ))
    }

    /// Emisor y número de serie en DER: lo que identifica al certificado sea cual sea su almacén.
    pub fn issuer_and_serial(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let certificate = Certificate::from_der(&self.der).ok()?;
        let tbs = certificate.tbs_certificate();
        let issuer = tbs.issuer().to_der().ok()?;
        Some((issuer, tbs.serial_number().as_bytes().to_vec()))
    }

    /// Si los dos son el mismo certificado, en el mismo almacén o en otro.
    pub fn is_a_copy_of(&self, other: &Self) -> bool {
        match (self.issuer_and_serial(), other.issuer_and_serial()) {
            (Some(mine), Some(theirs)) => mine == theirs,
            _ => self.reference().is_the_same_as(other.reference()),
        }
    }

    /// La clase de clave pública que lleva dentro, si se sabe leer.
    pub fn key_kind(&self) -> Option<KeyKind> {
        let certificate = Certificate::from_der(&self.der).ok()?;
        let oid = certificate
            .tbs_certificate()
            .subject_public_key_info()
            .algorithm
            .oid
            .to_string();
        match oid.as_str() {
            RSA_ENCRYPTION => Some(KeyKind::Rsa),
            EC_PUBLIC_KEY => Some(KeyKind::Ec),
            _ => None,
        }
    }

    /// Por su contenido no puede firmar: es de CA, o declara `keyUsage` sin firma (ADR-0025).
    pub fn cannot_sign_by_content(&self) -> bool {
        let Ok(certificate) = Certificate::from_der(&self.der) else {
            return false;
        };
        let tbs = certificate.tbs_certificate();

        if let Ok(Some((_, constraints))) = tbs.get_extension::<BasicConstraints>() {
            if constraints.ca {
                return true;
            }
        }

        if let Ok(Some((_, key_usage))) = tbs.get_extension::<KeyUsage>() {
            return !key_usage.digital_signature() && !key_usage.non_repudiation();
        }

        false
    }

    /// Si lo emite una CA del DNIe, por el emisor y nunca por la etiqueta del objeto.
    pub fn is_from_a_dnie(&self) -> bool {
        let Ok(certificate) = Certificate::from_der(&self.der) else {
            return false;
        };
        let issuer = certificate.tbs_certificate().issuer();
        let attribute = |oid| -> Option<String> {
            let value: x509_cert::ext::pkix::name::DirectoryString = issuer.by_oid(oid).ok()??;
            Some(value.value().to_uppercase())
        };
        attribute(COMMON_NAME).is_some_and(|name| name.starts_with("AC DNIE "))
            && attribute(ORGANIZATIONAL_UNIT).as_deref() == Some("DNIE")
            && attribute(ORGANIZATION).as_deref() == Some("DIRECCION GENERAL DE LA POLICIA")
            && attribute(COUNTRY).as_deref() == Some("ES")
    }

    /// Del DNIe y sin `nonRepudiation`: el de autenticación.
    pub fn is_a_dnie_authentication(&self) -> bool {
        self.is_from_a_dnie() && !self.declares_non_repudiation()
    }

    fn declares_non_repudiation(&self) -> bool {
        Certificate::from_der(&self.der).is_ok_and(|certificate| {
            matches!(
                certificate.tbs_certificate().get_extension::<KeyUsage>(),
                Ok(Some((_, usage))) if usage.non_repudiation()
            )
        })
    }

    /// Si es del Almacén de macOS con la clave en un token del sistema, que se queda para las tarjetas.
    pub fn is_a_macos_token_identity(&self) -> bool {
        self.reference().store().class() == StoreClass::Macos
            && self.reference().key_provider().is_some()
    }

    /// Si es de una autoridad, con `CA:TRUE`.
    pub fn is_an_authority(&self) -> bool {
        Certificate::from_der(&self.der).is_ok_and(|certificate| {
            matches!(
                certificate.tbs_certificate().get_extension::<BasicConstraints>(),
                Ok(Some((_, constraints))) if constraints.ca
            )
        })
    }

    /// Estado del certificado en el instante actual.
    pub fn status(&self) -> CertificateStatus {
        self.status_at(SystemTime::now())
    }

    /// Estado del certificado en un instante determinado.
    pub fn status_at(&self, instant: SystemTime) -> CertificateStatus {
        let certificate = match Certificate::from_der(&self.der) {
            Ok(certificate) => certificate,
            Err(error) => {
                return CertificateStatus::Unreadable {
                    detail: error.to_string(),
                }
            }
        };

        let validity = certificate.tbs_certificate().validity();
        let not_before = validity.not_before.to_unix_duration();
        let not_after = validity.not_after.to_unix_duration();
        let now = instant.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);

        if now > not_after {
            CertificateStatus::Expired {
                not_after: not_after.as_secs(),
            }
        } else if now < not_before {
            CertificateStatus::NotYetValid {
                not_before: not_before.as_secs(),
            }
        } else {
            CertificateStatus::Valid {
                not_after: not_after.as_secs(),
            }
        }
    }
}

/// Certificado de un listado, con su asa acuñada y lo que la ventana enseña de él.
/// En calidad de qué firma el titular de un certificado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Capacity {
    /// A título personal, también con seudónimo.
    Personal,
    /// En nombre de la entidad que representa.
    Representative { entity: String },
    /// Como la propia entidad, sin persona física detrás.
    EntitySeal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedCertificate {
    /// Asa opaca asignada al listar.
    pub id: String,
    pub label: String,
    pub holder_name: String,
    /// El `CN` tal y como lo estampa la firma visible.
    pub stamped_signer: String,
    /// Nombre de pila, vacío si el certificado no lo trae.
    pub given_name: String,
    /// Primer apellido, vacío si el certificado no lo trae.
    pub surname: String,
    pub id_number: String,
    /// La entidad representada (`organizationIdentifier`), o nada si el certificado no la lleva.
    pub organization_identifier: Option<String>,
    pub capacity: Capacity,
    pub issuer: String,
    /// Número de serie del certificado, en base diez.
    pub certificate_serial_number: String,
    /// Clase de almacén de la copia tras el asa.
    pub store: crate::identity::domain::store::StoreClass,
    /// Las clases de almacén donde está, por orden de preferencia.
    pub stores: Vec<crate::identity::domain::store::StoreClass>,
    /// Si lo emite una CA del DNIe.
    pub from_a_dnie: bool,
    pub status: CertificateStatus,
    /// Si alguna de sus copias fue la usada en la última firma.
    pub remembered: bool,
    /// Si es el certificado por defecto en las sedes (ADR-0010).
    pub site_default: bool,
    /// Si es el que `sticky` fijó en la sesión de sede en curso (ADR-0010).
    pub stuck: bool,
    /// Si rFirma lo instaló desde un `.p12` y, por tanto, se puede quitar.
    pub installed: bool,
}

#[cfg(test)]
mod tests;
