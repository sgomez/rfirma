//! Qué motor firma lo que pide la sede: rades con su feature, el puente sin ella (ADR-0001).

use std::collections::BTreeMap;

use super::super::{
    begin_for_the_site, CycleFailure, DeclaredByTheSite, DocumentToSign, SigningSession,
};
#[cfg(feature = "rades")]
use super::super::{finish, sign_on_token};
use super::ATokenThatMarksWhatItSigns;
use crate::documents::domain::document::Document;
use crate::identity::application::tests::TestAuthority;
use crate::identity::domain::algorithm::SignatureAlgorithm;
use crate::identity::domain::certificate::TokenCertificate;
#[cfg(feature = "rades")]
use crate::identity::domain::protected_secret::ProtectedSecret;
use crate::identity::domain::secret::StoreSecret;
#[cfg(feature = "rades")]
use crate::signing::application::rades::tests::fake_tsa::{Conduct, FakeTsa};
use crate::signing::application::tests::{DocumentsInMemory, NoIsolate};
#[cfg(feature = "rades")]
use crate::signing::domain::bridge::BridgeError;
use crate::signing::domain::bridge::SignatureOperation;
#[cfg(feature = "rades")]
use crate::signing::domain::isolate_gone::IsolateGone;
use crate::signing::domain::Format;
#[cfg(feature = "rades")]
use crate::signing::ports::{Bridge, IsolateHost};

const SITE_DATA_PATH: &str = "/run/user/1000/sede/datos.bin";
const SITE_DATA: &[u8] = b"los datos de la sede";

#[cfg(not(feature = "rades"))]
fn a_site_signature_begun_in(
    format: Format,
    session: &SigningSession,
) -> Result<StoreSecret, CycleFailure> {
    a_site_signature_begun_with(&BTreeMap::new(), format, session)
}

fn a_site_signature_begun_with(
    parameters: &BTreeMap<String, String>,
    format: Format,
    session: &SigningSession,
) -> Result<StoreSecret, CycleFailure> {
    begin_for_the_site(
        &DocumentsInMemory::default().with(SITE_DATA_PATH, SITE_DATA),
        the_site_document(),
        &a_signing_certificate(),
        DeclaredByTheSite {
            format,
            algorithm: SignatureAlgorithm::Sha256Ecdsa,
            operation: SignatureOperation::Sign,
            parameters,
            allow_unregistered_signatures: false,
        },
        &ATokenThatMarksWhatItSigns,
        &NoIsolate,
        session,
    )
}

fn the_site_document() -> DocumentToSign {
    DocumentToSign {
        handle: "asa".to_owned(),
        document: Document::opened(SITE_DATA_PATH),
    }
}

fn a_signing_certificate() -> TokenCertificate {
    TestAuthority::root("FIRMANTE DE PRUEBAS").as_certificate("FIRMA")
}

#[cfg(not(feature = "rades"))]
#[test]
fn without_rades_a_cms_and_a_cades_for_the_site_go_to_the_bridge() {
    for format in [Format::Cms, Format::Cades] {
        let refused = a_site_signature_begun_in(format, &SigningSession::default())
            .expect_err("sin rades los prefirma el puente, que en grada A no está");

        assert!(
            format!("{refused:?}").contains("no hay libreria en grada A"),
            "{format}: {refused:?}"
        );
    }
}

/// Un token que devuelve un `ECDSA-Sig-Value` con la forma debida, sin firmar nada.
#[cfg(feature = "rades")]
struct AnEcdsaShapedToken;

#[cfg(feature = "rades")]
impl crate::signing::ports::Signer for AnEcdsaShapedToken {
    fn secret_of(
        &self,
        reference: &crate::identity::domain::certificate::CertificateRef,
    ) -> Result<
        crate::identity::domain::secret::StoreSecret,
        crate::identity::domain::error::TokenError,
    > {
        ATokenThatMarksWhatItSigns.secret_of(reference)
    }

    fn offers(
        &self,
        reference: &crate::identity::domain::certificate::CertificateRef,
        algorithm: crate::identity::domain::algorithm::SignatureAlgorithm,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        ATokenThatMarksWhatItSigns.offers(reference, algorithm)
    }

    fn sign_with_secret(
        &self,
        _reference: &crate::identity::domain::certificate::CertificateRef,
        _secret: &crate::identity::domain::protected_secret::ProtectedSecret,
        _algorithm: crate::identity::domain::algorithm::SignatureAlgorithm,
        _data: &[u8],
    ) -> Result<Vec<u8>, crate::identity::domain::error::TokenError> {
        Ok(vec![0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01])
    }

    fn accepts_the_secret(
        &self,
        reference: &crate::identity::domain::certificate::CertificateRef,
        secret: &crate::identity::domain::protected_secret::ProtectedSecret,
    ) -> Result<(), crate::identity::domain::error::TokenError> {
        ATokenThatMarksWhatItSigns.accepts_the_secret(reference, secret)
    }
}

/// Un hilo del puente que no se puede abrir: la prueba revienta si alguien lo intenta.
#[cfg(feature = "rades")]
struct AShutIsolate;

#[cfg(feature = "rades")]
impl IsolateHost for AShutIsolate {
    fn run<T: Send + 'static>(
        &self,
        _task: impl FnOnce(&dyn Bridge) -> T + Send + 'static,
    ) -> Result<Result<T, BridgeError>, IsolateGone> {
        panic!("con rades no se abre el puente")
    }
}

/// El ciclo entero de una petición de la sede sobre ese documento, sin puente.
#[cfg(feature = "rades")]
fn operated_without_the_bridge(
    format: Format,
    operation: SignatureOperation,
    document: &[u8],
    parameters: &[(&str, &str)],
) -> Result<Vec<u8>, CycleFailure> {
    let session = SigningSession::default();
    let parameters = parameters
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();

    begin_for_the_site(
        &DocumentsInMemory::default().with(SITE_DATA_PATH, document),
        the_site_document(),
        &a_signing_certificate(),
        DeclaredByTheSite {
            format,
            algorithm: SignatureAlgorithm::Sha256Ecdsa,
            operation,
            parameters: &parameters,
            allow_unregistered_signatures: false,
        },
        &AnEcdsaShapedToken,
        &AShutIsolate,
        &session,
    )?;
    sign_on_token(
        &AnEcdsaShapedToken,
        &session,
        &ProtectedSecret::from_str(""),
    )?;
    let signed = finish(&AShutIsolate, &session)?;

    Ok(signed.completed.signed_document().to_vec())
}

#[cfg(feature = "rades")]
fn signed_for_the_site_without_the_bridge(format: Format) -> Vec<u8> {
    operated_without_the_bridge(format, SignatureOperation::Sign, SITE_DATA, &[])
        .expect("rades firma sin el hilo del puente")
}

#[cfg(feature = "rades")]
#[test]
fn with_rades_the_three_operations_of_cades_cms_and_asic_s_never_open_the_bridge() {
    use SignatureOperation::{Cosign, Countersign, Sign};
    let implicit = [("mode", "implicit")];

    for format in [Format::Cades, Format::Cms] {
        let first =
            operated_without_the_bridge(format, Sign, SITE_DATA, &implicit).expect("rades firma");
        for operation in [Cosign, Countersign] {
            operated_without_the_bridge(format, operation, &first, &implicit)
                .unwrap_or_else(|failure| panic!("{format} {operation:?}: {failure:?}"));
        }
    }
    signed_for_the_site_without_the_bridge(Format::CadesAsicS);

    for format in [Format::Cades, Format::Cms, Format::CadesAsicS] {
        for (operation, parameters) in [
            (Sign, &[("allowSignLTSignature", "true")][..]),
            (Cosign, &[]),
            (Countersign, &[]),
        ] {
            operated_without_the_bridge(format, operation, SITE_DATA, parameters)
                .expect_err("rades rechaza la petición");
        }
    }
}

#[cfg(feature = "rades")]
#[test]
fn with_rades_a_cms_for_the_site_is_presigned_and_postsigned_without_the_bridge() {
    let signed = operated_without_the_bridge(
        Format::Cms,
        SignatureOperation::Sign,
        SITE_DATA,
        &[("mode", "implicit")],
    )
    .expect("rades firma sin el hilo del puente");

    let decoded = ::rades::cades::decode(&signed).expect("sale un CMS");
    assert_eq!(decoded.content(), Some(SITE_DATA));
}

#[cfg(feature = "rades")]
#[test]
fn with_rades_a_cades_asic_s_for_the_site_is_presigned_and_postsigned_without_the_bridge() {
    let signed = signed_for_the_site_without_the_bridge(Format::CadesAsicS);

    let container = ::rades::asic::Container::open(&signed).expect("sale un ASiC-S");
    assert_eq!(container.data_objects()[0].content(), SITE_DATA);
}

#[cfg(feature = "rades")]
fn signed_with_a_stamp_from(
    tsa: std::sync::Arc<FakeTsa>,
) -> Result<crate::signing::application::session::Signed, CycleFailure> {
    let session = SigningSession::stamping_with(tsa);
    let parameters = BTreeMap::from(
        [
            ("tsaURL", "https://alicia:la-de-la-url@tsa.example/"),
            ("tsaUsr", "alicia"),
            ("tsaPwd", "la-de-tsaPwd"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned())),
    );
    a_site_signature_begun_with(&parameters, Format::Cades, &session).expect("rades prefirma");
    sign_on_token(
        &AnEcdsaShapedToken,
        &session,
        &ProtectedSecret::from_str(""),
    )
    .expect("el token firma");
    finish(&NoIsolate, &session)
}

#[cfg(feature = "rades")]
#[test]
fn with_rades_the_tsa_of_the_session_stamps_what_the_site_asks() {
    let tsa = FakeTsa::that(Conduct::Stamps);

    let signed = signed_with_a_stamp_from(tsa.clone()).expect("rades postfirma");

    let decoded =
        ::rades::cades::decode(signed.completed.signed_document()).expect("sale un CAdES");
    assert_eq!(decoded.signers()[0].signature_time_stamps().len(), 1);
    assert_eq!(tsa.heard().len(), 1);
}

#[cfg(feature = "rades")]
#[test]
fn a_tsa_that_fails_is_told_to_the_window_and_the_site_as_saf_09_without_its_credentials() {
    let failure = signed_with_a_stamp_from(FakeTsa::that(Conduct::Refuses))
        .err()
        .expect("sin sello no hay firma");

    let debug = format!("{failure:?}");
    let (told, code) = crate::signing::adapters::failures::told_of_cycle(&failure);
    assert_eq!(
        code,
        crate::site::domain::protocol::SafCode::SignatureFailed
    );
    let shown = format!("{debug} {told:?}");
    assert!(shown.contains("https://tsa.example"), "{shown}");
    for secret in ["alicia", "la-de-la-url", "la-de-tsaPwd"] {
        assert!(!shown.contains(secret), "sale «{secret}»: {shown}");
    }
}

#[test]
fn the_debug_of_what_the_site_declares_leaves_its_parameters_out() {
    let parameters = BTreeMap::from([("tsaPwd".to_owned(), "la-de-tsaPwd".to_owned())]);

    let declared = DeclaredByTheSite {
        format: Format::Cades,
        algorithm: SignatureAlgorithm::Sha256Ecdsa,
        operation: SignatureOperation::Sign,
        parameters: &parameters,
        allow_unregistered_signatures: false,
    };

    assert!(!format!("{declared:?}").contains("la-de-tsaPwd"));
}
