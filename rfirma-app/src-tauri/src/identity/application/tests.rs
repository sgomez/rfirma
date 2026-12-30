//! Los dobles de los puertos de `identity` y los certificados de prueba que comparten las gradas A de todos los contextos.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::identity::application::certificates::ListedCertificates;
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::browsers::{browser_named, BrowserChannel, NssOwner};
use crate::identity::domain::certificate::{CertificateRef, TokenCertificate};
use crate::identity::domain::error::{Situation, TokenError};
use crate::identity::domain::secret::StoreSecret;
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::identity::domain::store::Store;
use crate::identity::domain::store::StoreClass;
use crate::identity::ports::{CertificateMemory, Token};
use crate::memory_error::MemoryError;
use crate::site::domain::local_ca::{generate_key, random_serial, LocalCa};
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::x509::{X509Name, X509NameRef, X509};

/// Un token sin certificados que no sabe firmar: cada almacén está vacío.
pub(crate) struct NoToken;

impl Token for NoToken {
    fn accepts_the_secret(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        Ok(())
    }

    fn list(&self, _store: &Store) -> Result<Vec<TokenCertificate>, TokenError> {
        Ok(Vec::new())
    }

    fn every_certificate(&self, _store: &Store) -> Result<Vec<TokenCertificate>, TokenError> {
        Ok(Vec::new())
    }

    fn list_authenticated(
        &self,
        _store: &Store,
        _pin: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<Vec<TokenCertificate>, TokenError> {
        Ok(Vec::new())
    }

    fn secret_of(&self, _reference: &CertificateRef) -> Result<StoreSecret, TokenError> {
        Ok(StoreSecret::NotNeeded)
    }

    fn offers(
        &self,
        _reference: &CertificateRef,
        _algorithm: SignatureAlgorithm,
    ) -> Result<(), TokenError> {
        Ok(())
    }

    fn sign_with_secret(
        &self,
        _reference: &CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        _algorithm: SignatureAlgorithm,
        _data: &[u8],
    ) -> Result<Vec<u8>, TokenError> {
        Err(TokenError::new(
            Situation::CertificateNotFound,
            "este token no tiene con que firmar",
        ))
    }

    fn import_pkcs12(
        &self,
        _directory: &Path,
        _pkcs12: &[u8],
        _password: &str,
        _pin: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<Store, TokenError> {
        Err(TokenError::new(
            Situation::Pkcs12Unreadable,
            "este token no importa nada",
        ))
    }

    fn remove_certificate(
        &self,
        _directory: &Path,
        _reference: &CertificateRef,
        _pin: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), TokenError> {
        Err(TokenError::new(
            Situation::CertificateNotFound,
            "este token no quita nada",
        ))
    }
}

/// Un perfil del Firefox nativo en `profile`, con el dueño que le daría el descubrimiento.
pub(crate) fn a_firefox_profile_store(softoken: &str, profile: &str) -> Store {
    let firefox = browser_named("Firefox").expect("Firefox esta en la tabla");
    Store::nss(softoken, Path::new(profile)).owned_by(NssOwner::Browser {
        browser: firefox,
        channel: BrowserChannel::Native,
    })
}

/// La clase de almacén de un perfil del Firefox nativo.
pub(crate) fn a_firefox_class() -> StoreClass {
    StoreClass::Browser(NssOwner::Browser {
        browser: browser_named("Firefox").expect("Firefox esta en la tabla"),
        channel: BrowserChannel::Native,
    })
}

/// Construye un certificado de prueba con la etiqueta y DER proporcionados.
pub(crate) fn a_certificate(label: &str, der: &[u8]) -> TokenCertificate {
    a_certificate_with_id(label, 0x01, der)
}

/// Construye un certificado de prueba especificando su CKA_ID.
pub(crate) fn a_certificate_with_id(label: &str, cka_id: u8, der: &[u8]) -> TokenCertificate {
    TokenCertificate::new(
        CertificateRef::new(
            "/usr/lib/softhsm/libsofthsm2.so",
            "rfirma-test",
            label,
            vec![cka_id],
        ),
        der.to_vec(),
    )
}

/// El certificado de titular de un `.p12` del kit FNMT de `testdata/fnmt/`, todos con contraseña `1234`.
pub(crate) fn a_kit_certificate(file: &str) -> TokenCertificate {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/fnmt")
        .join(file);
    let p12 = std::fs::read(&path).expect("el .p12 del kit deberia leerse");
    let der = openssl::pkcs12::Pkcs12::from_der(&p12)
        .and_then(|p12| p12.parse2("1234"))
        .expect("el .p12 del kit deberia abrirse con 1234")
        .cert
        .expect("el .p12 del kit deberia traer su certificado")
        .to_der()
        .expect("el certificado deberia poder salir en DER");
    a_certificate(file, &der)
}

/// Construye un certificado X.509 válido generado con la CA local de pruebas.
pub(crate) fn a_usable_certificate(label: &str) -> TokenCertificate {
    let ca = LocalCa::unmarked_for_test().expect("la CA local deberia generarse");
    let der = ca
        .certificate()
        .to_der()
        .expect("el certificado deberia poder salir en DER");
    a_certificate(label, &der)
}

/// Construye un certificado X.509 autofirmado con una clave RSA de 2048 bits.
pub(crate) fn an_rsa_certificate(label: &str) -> TokenCertificate {
    let key =
        PKey::from_rsa(openssl::rsa::Rsa::generate(2048).expect("deberia generarse la clave RSA"))
            .expect("deberia envolverse la clave RSA");
    let mut name = X509Name::builder().expect("deberia poder construirse un nombre");
    name.append_entry_by_nid(Nid::COMMONNAME, label)
        .expect("el nombre comun deberia entrar");
    let name = name.build();

    let mut builder = X509::builder().expect("deberia poder construirse un certificado");
    builder.set_version(2).expect("la version deberia ponerse");
    builder
        .set_serial_number(&random_serial().expect("el serie deberia generarse"))
        .expect("el serie deberia ponerse");
    builder
        .set_subject_name(&name)
        .expect("el titular deberia ponerse");
    builder
        .set_issuer_name(&name)
        .expect("el emisor deberia ponerse");
    builder.set_pubkey(&key).expect("la clave deberia ponerse");
    builder
        .set_not_before(&Asn1Time::days_from_now(0).expect("deberia haber fecha"))
        .expect("el inicio deberia ponerse");
    builder
        .set_not_after(&Asn1Time::days_from_now(30).expect("deberia haber fecha"))
        .expect("el fin deberia ponerse");
    builder
        .sign(&key, MessageDigest::sha256())
        .expect("el certificado de pruebas deberia firmarse");

    let der = builder
        .build()
        .to_der()
        .expect("el certificado deberia poder salir en DER");
    a_certificate(label, &der)
}

/// Construye un certificado X.509 caducado: en vigor hace sesenta días, hasta hace treinta.
pub(crate) fn an_expired_certificate(label: &str) -> TokenCertificate {
    let not_before = SystemTime::now() - Duration::from_secs(60 * 24 * 60 * 60);
    let not_after = SystemTime::now() - Duration::from_secs(30 * 24 * 60 * 60);

    let key = generate_key().expect("la clave de pruebas deberia generarse");
    let mut name = X509Name::builder().expect("deberia poder construirse un nombre");
    name.append_entry_by_nid(Nid::COMMONNAME, label)
        .expect("el nombre comun deberia entrar");
    let name = name.build();

    let mut builder = X509::builder().expect("deberia poder construirse un certificado");
    builder.set_version(2).expect("la version deberia ponerse");
    builder
        .set_serial_number(&random_serial().expect("el serie deberia generarse"))
        .expect("el serie deberia ponerse");
    builder
        .set_subject_name(&name)
        .expect("el titular deberia ponerse");
    builder
        .set_issuer_name(&name)
        .expect("el emisor deberia ponerse");
    builder.set_pubkey(&key).expect("la clave deberia ponerse");
    builder
        .set_not_before(&unix_time(not_before))
        .expect("el inicio deberia ponerse");
    builder
        .set_not_after(&unix_time(not_after))
        .expect("el fin deberia ponerse");
    builder
        .sign(&key, MessageDigest::sha256())
        .expect("el certificado de pruebas deberia firmarse");

    let der = builder
        .build()
        .to_der()
        .expect("el certificado deberia poder salir en DER");
    a_certificate(label, &der)
}

/// Construye un certificado de representante, con `organizationIdentifier` (2.5.4.97) en el subject.
pub(crate) fn a_representative_certificate(
    label: &str,
    common_name: &str,
    organization_identifier: &str,
) -> TokenCertificate {
    let mut name = X509Name::builder().expect("deberia poder construirse un nombre");
    name.append_entry_by_nid(Nid::COMMONNAME, common_name)
        .expect("el nombre comun deberia entrar");
    name.append_entry_by_text("organizationIdentifier", organization_identifier)
        .expect("el organizationIdentifier deberia entrar");
    certificate_with_subject(label, name.build())
}

/// Construye un certificado de representante con `organizationName` (2.5.4.10), `organizationIdentifier` (2.5.4.97), `GN` y `SN` en el subject.
pub(crate) fn a_representative_certificate_of_a_natural_person(
    label: &str,
    common_name: &str,
    given_name: &str,
    surname: &str,
    organization_name: &str,
    organization_identifier: &str,
) -> TokenCertificate {
    let mut name = X509Name::builder().expect("deberia poder construirse un nombre");
    name.append_entry_by_nid(Nid::COMMONNAME, common_name)
        .expect("el nombre comun deberia entrar");
    name.append_entry_by_nid(Nid::GIVENNAME, given_name)
        .expect("el nombre de pila deberia entrar");
    name.append_entry_by_nid(Nid::SURNAME, surname)
        .expect("el apellido deberia entrar");
    name.append_entry_by_nid(Nid::ORGANIZATIONNAME, organization_name)
        .expect("el nombre de la entidad deberia entrar");
    name.append_entry_by_text("organizationIdentifier", organization_identifier)
        .expect("el organizationIdentifier deberia entrar");
    certificate_with_subject(label, name.build())
}

/// Firma un certificado autofirmado con el subject dado, para las pruebas que necesitan RDN concretos.
fn certificate_with_subject(label: &str, name: X509Name) -> TokenCertificate {
    let key = generate_key().expect("la clave de pruebas deberia generarse");

    let mut builder = X509::builder().expect("deberia poder construirse un certificado");
    builder.set_version(2).expect("la version deberia ponerse");
    builder
        .set_serial_number(&random_serial().expect("el serie deberia generarse"))
        .expect("el serie deberia ponerse");
    builder
        .set_subject_name(&name)
        .expect("el titular deberia ponerse");
    builder
        .set_issuer_name(&name)
        .expect("el emisor deberia ponerse");
    builder.set_pubkey(&key).expect("la clave deberia ponerse");
    builder
        .set_not_before(&Asn1Time::days_from_now(0).expect("deberia haber fecha"))
        .expect("el inicio deberia ponerse");
    builder
        .set_not_after(&Asn1Time::days_from_now(30).expect("deberia haber fecha"))
        .expect("el fin deberia ponerse");
    builder
        .sign(&key, MessageDigest::sha256())
        .expect("el certificado de pruebas deberia firmarse");

    let der = builder
        .build()
        .to_der()
        .expect("el certificado deberia poder salir en DER");
    a_certificate(label, &der)
}

/// Un certificado vigente de un DNIe, en DER: el de firma lleva `nonRepudiation`; el de autenticación, no.
pub(crate) fn a_dnie_der(common_name: &str, for_signing: bool) -> Vec<u8> {
    let key = generate_key().expect("la clave de pruebas deberia generarse");
    let mut subject = X509Name::builder().expect("deberia poder construirse un nombre");
    subject
        .append_entry_by_nid(Nid::COMMONNAME, common_name)
        .expect("el nombre comun deberia entrar");
    let mut issuer = X509Name::builder().expect("deberia poder construirse un nombre");
    for (field, value) in [
        ("C", "ES"),
        ("O", "DIRECCION GENERAL DE LA POLICIA"),
        ("OU", "DNIE"),
        ("CN", "AC DNIE 004"),
    ] {
        issuer
            .append_entry_by_text(field, value)
            .expect("el atributo del emisor deberia entrar");
    }
    let mut usage = openssl::x509::extension::KeyUsage::new();
    usage.critical().digital_signature();
    if for_signing {
        usage.non_repudiation();
    }

    let mut builder = X509::builder().expect("deberia poder construirse un certificado");
    builder.set_version(2).expect("la version deberia ponerse");
    builder
        .set_serial_number(&random_serial().expect("el serie deberia generarse"))
        .expect("el serie deberia ponerse");
    builder
        .set_subject_name(&subject.build())
        .expect("el titular deberia ponerse");
    builder
        .set_issuer_name(&issuer.build())
        .expect("el emisor deberia ponerse");
    builder.set_pubkey(&key).expect("la clave deberia ponerse");
    builder
        .set_not_before(&Asn1Time::days_from_now(0).expect("deberia haber fecha"))
        .expect("el inicio deberia ponerse");
    builder
        .set_not_after(&Asn1Time::days_from_now(30).expect("deberia haber fecha"))
        .expect("el fin deberia ponerse");
    builder
        .append_extension(usage.build().expect("keyUsage deberia construirse"))
        .expect("keyUsage deberia anadirse");
    builder
        .sign(&key, MessageDigest::sha256())
        .expect("el certificado de pruebas deberia firmarse");
    builder
        .build()
        .to_der()
        .expect("el certificado deberia poder salir en DER")
}

fn unix_time(instant: SystemTime) -> Asn1Time {
    let secs = instant
        .duration_since(UNIX_EPOCH)
        .expect("el instante deberia ser posterior a 1970")
        .as_secs();
    Asn1Time::from_unix(secs as i64).expect("deberia poder construirse la fecha")
}

/// Una memoria que no recuerda ningún certificado y no escribe en ningún sitio.
pub(crate) struct NoMemory;

impl CertificateMemory for NoMemory {
    fn remembered_certificate(&self) -> Option<CertificateRef> {
        None
    }

    fn remember_the_certificate(&self, _reference: &CertificateRef) -> Result<(), MemoryError> {
        Ok(())
    }

    fn forget_the_certificate(&self) -> Result<(), MemoryError> {
        Ok(())
    }

    fn site_default_certificate(&self) -> Option<SiteDefaultCertificate> {
        None
    }

    fn remember_the_site_default(
        &self,
        _certificate: &TokenCertificate,
    ) -> Result<(), MemoryError> {
        Ok(())
    }

    fn forget_the_site_default(&self) -> Result<(), MemoryError> {
        Ok(())
    }
}

/// Inicializa un registro de certificados listados y devuelve sus identificadores.
pub(crate) fn listed_from(certificates: &[TokenCertificate]) -> (ListedCertificates, Vec<String>) {
    let listed = ListedCertificates::new();
    let handles = listed.replace(
        certificates
            .iter()
            .map(|certificate| certificate.reference().clone()),
    );
    (listed, handles)
}

/// Una autoridad de pruebas: un certificado de verdad y la clave con la que emite los que cuelgan de él.
pub(crate) struct TestAuthority {
    certificate: X509,
    key: PKey<Private>,
}

impl TestAuthority {
    /// Una raíz autofirmada con ese nombre común.
    pub(crate) fn root(common_name: &str) -> Self {
        Self::built(common_name, None, None)
    }

    /// Una raíz autofirmada con ese nombre común y ese número de serie.
    pub(crate) fn root_with_serial(common_name: &str, serial: u32) -> Self {
        Self::built(common_name, None, Some(serial))
    }

    /// Otra autoridad emitida por esta, con ese nombre común.
    pub(crate) fn issues(&self, common_name: &str) -> Self {
        Self::built(common_name, Some(self), None)
    }

    /// El certificado en DER.
    pub(crate) fn der(&self) -> Vec<u8> {
        self.certificate
            .to_der()
            .expect("el certificado de pruebas deberia salir en DER")
    }

    /// El certificado como certificado del token, con esa etiqueta.
    pub(crate) fn as_certificate(&self, label: &str) -> TokenCertificate {
        a_certificate(label, &self.der())
    }

    fn built(common_name: &str, issuer: Option<&Self>, serial: Option<u32>) -> Self {
        let key = generate_key().expect("la clave de pruebas deberia generarse");
        let mut name = X509Name::builder().expect("deberia poder construirse un nombre");
        name.append_entry_by_nid(Nid::COMMONNAME, common_name)
            .expect("el nombre comun deberia entrar");
        let name = name.build();
        let issuer_name: &X509NameRef = match issuer {
            Some(authority) => authority.certificate.subject_name(),
            None => &name,
        };

        let mut builder = X509::builder().expect("deberia poder construirse un certificado");
        builder.set_version(2).expect("la version deberia ponerse");
        let serial = match serial {
            Some(fixed) => BigNum::from_u32(fixed)
                .and_then(|number| number.to_asn1_integer())
                .expect("el serie fijo deberia construirse"),
            None => random_serial().expect("el serie deberia generarse"),
        };
        builder
            .set_serial_number(&serial)
            .expect("el serie deberia ponerse");
        builder
            .set_subject_name(&name)
            .expect("el titular deberia ponerse");
        builder
            .set_issuer_name(issuer_name)
            .expect("el emisor deberia ponerse");
        builder.set_pubkey(&key).expect("la clave deberia ponerse");
        builder
            .set_not_before(&Asn1Time::days_from_now(0).expect("deberia haber fecha"))
            .expect("el inicio deberia ponerse");
        builder
            .set_not_after(&Asn1Time::days_from_now(30).expect("deberia haber fecha"))
            .expect("el fin deberia ponerse");
        builder
            .sign(
                issuer.map_or(&key, |authority| &authority.key),
                MessageDigest::sha256(),
            )
            .expect("el certificado de pruebas deberia firmarse");

        Self {
            certificate: builder.build(),
            key,
        }
    }
}
