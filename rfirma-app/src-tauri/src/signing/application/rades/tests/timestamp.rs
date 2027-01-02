//! El sello de tiempo que pide `tsaURL`, con una TSA de mentira tras el puerto (ADR-0030).

use ::rades::asic::Container;
use ::rades::cades::Signer;
use ::rades::ObjectIdentifier;
use x509_cert::der::Encode;

use super::cades::A_POLICY;
use super::fake_tsa::{Conduct, FakeTsa};
use super::{
    a_chain_with, an_rsa_key, b64, completed, openssl_verifies, token_signs, Chain, Rades,
    AN_INSTANT, A_DOCUMENT,
};
use crate::signing::domain::bridge::{
    BridgeError, Format, PostSignRequest, PreSignRequest, PreSignature, SignatureOperation,
};
use crate::signing::ports::Bridge;

const ALGORITHM: &str = "SHA256withRSA";
const STAMPED: [Format; 3] = [Format::Cades, Format::Cms, Format::CadesAsicS];
const A_TSA: &str = "tsaURL=https\\://tsa.example/sello\n";

fn presigned(
    rades: &Rades,
    chain: &Chain,
    format: Format,
    extra_params: &str,
) -> Result<PreSignature, BridgeError> {
    rades.presign(PreSignRequest {
        format,
        operation: SignatureOperation::Sign,
        document_b64: &b64(A_DOCUMENT),
        algorithm: ALGORITHM,
        certificate_chain_b64: &chain.b64(),
        extra_params,
    })
}

/// La postfirma de una prefirma que tiene que salir: lo que falle aquí, falla después del PIN.
fn postsigned(
    tsa: &std::sync::Arc<FakeTsa>,
    format: Format,
    extra_params: &str,
) -> Result<Vec<u8>, BridgeError> {
    let chain = a_chain_with(an_rsa_key());
    let rades = Rades::at(|| AN_INSTANT).stamping_with(Some(tsa.clone()));
    let presigned = presigned(&rades, &chain, format, extra_params).expect("la prefirma sale");
    assert!(tsa.heard().is_empty(), "la prefirma no llama a la TSA");
    let signatures = presigned
        .signed_one_by_one(|pre| Ok::<_, ()>(token_signs(&chain.signer.key, ALGORITHM, pre)))
        .expect("el token firma");
    let sealed = presigned
        .sealed_with(signatures, presigned.stamp())
        .expect("el sello de sesión vuelve intacto");
    rades.postsign(PostSignRequest {
        format,
        document_b64: &b64(A_DOCUMENT),
        certificate_chain_b64: &chain.b64(),
        sealed: &sealed,
    })
}

/// El CMS que sale, el de dentro si es un contenedor.
fn cms_in(format: Format, signed: &[u8]) -> Vec<u8> {
    if format != Format::CadesAsicS {
        return signed.to_vec();
    }
    let container = Container::open(signed).expect("rades abre su ASiC-S");
    container.signature_files()[0].bytes().to_vec()
}

fn only_signer(signature: &[u8]) -> Signer {
    let decoded = ::rades::cades::decode(signature).expect("rades lee la firma");
    let [signer] = decoded.signers() else {
        panic!("hay un firmante");
    };
    signer.clone()
}

fn refused_before_the_token(format: Format, extra_params: &str) -> BridgeError {
    let tsa = FakeTsa::that(Conduct::Stamps);
    presigned(
        &Rades::at(|| AN_INSTANT).stamping_with(Some(tsa)),
        &a_chain_with(an_rsa_key()),
        format,
        extra_params,
    )
    .expect_err("la prefirma no sale")
}

#[test]
fn a_signature_that_asks_for_a_stamp_leaves_with_the_one_of_its_own_value() {
    for format in STAMPED {
        let tsa = FakeTsa::that(Conduct::Stamps);

        let signed = postsigned(&tsa, format, &format!("{A_TSA}mode=implicit\n"))
            .expect("la postfirma sale");

        let signature = cms_in(format, &signed);
        let signer = only_signer(&signature);
        let [stamp] = signer.signature_time_stamps() else {
            panic!("{format}: la firma lleva un sello");
        };
        assert_eq!(
            stamp.imprint().digest(),
            openssl::sha::sha512(signer.signature_value()),
            "{format}"
        );
        let detached = (format == Format::CadesAsicS).then_some(A_DOCUMENT);
        assert_eq!(
            openssl_verifies(&signature, detached),
            A_DOCUMENT,
            "{format}"
        );
        assert_eq!(tsa.heard().len(), 1, "{format}");
    }
}

#[test]
fn the_stamped_container_still_holds_the_document() {
    let tsa = FakeTsa::that(Conduct::Stamps);

    let signed = postsigned(&tsa, Format::CadesAsicS, A_TSA).expect("la postfirma sale");

    let container = Container::open(&signed).expect("rades abre su ASiC-S");
    assert_eq!(container.data_objects()[0].content(), A_DOCUMENT);
    assert_eq!(container.signature_files().len(), 1);
}

#[test]
fn whatever_goes_wrong_with_the_tsa_no_signature_leaves() {
    for format in STAMPED {
        for conduct in [
            Conduct::Refuses,
            Conduct::DoesNotAnswer,
            Conduct::AnswersAWebPage,
            Conduct::StampsAnotherSignature,
        ] {
            let failure = postsigned(&FakeTsa::that(conduct), format, A_TSA)
                .expect_err("sin sello no hay firma");

            assert!(
                matches!(&failure, BridgeError::Failed(why) if why.contains("https://tsa.example")),
                "{format} {conduct:?}: {failure}"
            );
        }
    }
}

#[test]
fn without_a_tsa_url_or_with_a_blank_one_nothing_is_asked_whatever_the_other_keys_say() {
    let the_rest = "tsaPolicy=x\ntsaHashAlgorithm=MD5\ntsaRequireCert=false\ntsaPwd=p\n\
        tsaSslPkcs12File=f\ntsaSslKeyStore=k\ntsaOtra=1\nverifyHostname=false\ntsType=2\n";
    for format in STAMPED {
        for url in ["", "tsaURL=\n", "tsaURL=\\u0020\n"] {
            let tsa = FakeTsa::that(Conduct::Stamps);

            let signed = postsigned(&tsa, format, &format!("{url}{the_rest}"))
                .expect("sale sin sello y sin fallar");

            let signer = only_signer(&cms_in(format, &signed));
            assert!(signer.unsigned_attributes().is_empty(), "{format} {url}");
            assert!(tsa.heard().is_empty(), "{format} {url}");
        }
    }
}

#[test]
fn a_stamped_signature_is_cosigned_and_countersigned_keeping_its_only_stamp() {
    for format in [Format::Cades, Format::Cms] {
        let stamped =
            postsigned(&FakeTsa::that(Conduct::Stamps), format, A_TSA).expect("la postfirma sale");
        for operation in [SignatureOperation::Cosign, SignatureOperation::Countersign] {
            let both = completed(
                format,
                operation,
                &a_chain_with(an_rsa_key()),
                &stamped,
                ALGORITHM,
                A_TSA,
            )
            .expect("la multifirma sale sin llamar a la TSA");

            let decoded = ::rades::cades::decode(&both).expect("rades lee la firma");
            let stamps: usize = decoded
                .signers()
                .iter()
                .flat_map(|signer| std::iter::once(signer).chain(signer.countersignatures()))
                .map(|signer| signer.signature_time_stamps().len())
                .sum();
            assert_eq!(stamps, 1, "{format} {operation:?}");
        }
    }
}

#[test]
fn ts_type_does_not_count() {
    let tsa = FakeTsa::that(Conduct::Stamps);

    let signed = postsigned(&tsa, Format::Cades, &format!("{A_TSA}tsType=2\n")).expect("sale");

    assert_eq!(only_signer(&signed).signature_time_stamps().len(), 1);
}

fn asked_with(extra_params: &str) -> (Vec<u8>, Vec<u8>) {
    let tsa = FakeTsa::that(Conduct::Stamps);
    postsigned(&tsa, Format::Cades, &format!("{A_TSA}{extra_params}")).expect("sale");
    let heard = tsa.heard();
    (heard[0].policy.clone(), heard[0].imprint.clone())
}

fn der_of(oid: &str) -> Vec<u8> {
    ObjectIdentifier::new_unwrap(oid)
        .to_der()
        .expect("el OID en DER")
}

#[test]
fn by_default_the_tsa_is_asked_for_the_policy_and_the_digest_of_autofirma() {
    let (policy, imprint) = asked_with("");

    assert_eq!(policy, der_of("0.4.0.2023.1.1"));
    assert!(super::contains(&imprint, &der_of("2.16.840.1.101.3.4.2.3")));
}

#[test]
fn the_tsa_is_asked_for_the_declared_policy_and_digest() {
    for (named, oid) in [
        ("SHA-256", "2.16.840.1.101.3.4.2.1"),
        ("sha384", "2.16.840.1.101.3.4.2.2"),
        (
            "http\\://www.w3.org/2001/04/xmlenc#sha256",
            "2.16.840.1.101.3.4.2.1",
        ),
        ("2.16.840.1.101.3.4.2.3", "2.16.840.1.101.3.4.2.3"),
    ] {
        let (policy, imprint) =
            asked_with(&format!("tsaPolicy=1.2.3.4\ntsaHashAlgorithm={named}\n"));

        assert_eq!(policy, der_of("1.2.3.4"), "{named}");
        assert!(super::contains(&imprint, &der_of(oid)), "{named}");
    }
}

#[test]
fn the_user_and_the_password_reach_the_tsa_and_not_the_url() {
    let tsa = FakeTsa::that(Conduct::Stamps);
    let declared = "tsaURL=https\\://a\\:b@tsa.example/sello\ntsaUsr=alicia\ntsaPwd=la clave\n\
        tsaRequireCert=true\n";

    postsigned(&tsa, Format::Cades, declared).expect("sale");

    let heard = &tsa.heard()[0];
    assert_eq!(heard.url, "https://tsa.example/sello");
    assert_eq!(
        heard.login,
        Some(("alicia".to_owned(), "la clave".to_owned()))
    );
}

#[test]
fn a_configuration_that_cannot_be_used_is_refused_before_the_token_with_its_key() {
    for (declared, named) in [
        ("tsaURL=http\\://tsa invalida\n", "tsaURL"),
        ("tsaURL=socket\\://tsa.example\\:318\n", "tsaURL"),
        ("tsaPolicy=AGE\n", "tsaPolicy=AGE"),
        ("tsaPolicy=\n", "tsaPolicy="),
        ("tsaHashAlgorithm=SHA-1\n", "tsaHashAlgorithm=SHA-1"),
        ("tsaHashAlgorithm=RIPEMD160\n", "tsaHashAlgorithm=RIPEMD160"),
        ("tsaRequireCert=False\n", "tsaRequireCert=False"),
        ("tsaPwd=x\n", "tsaPwd"),
        ("tsaSslPkcs12File=f\n", "tsaSslPkcs12File"),
        ("tsaSslPkcs12FilePassword=f\n", "tsaSslPkcs12FilePassword"),
        ("tsaSslKeyStore=f\n", "tsaSslKeyStore"),
        ("tsaSslKeyStorePassword=f\n", "tsaSslKeyStorePassword"),
        ("tsaSslKeyStoreType=f\n", "tsaSslKeyStoreType"),
        ("tsaSslTrustStore=f\n", "tsaSslTrustStore"),
        ("verifyHostname=false\n", "verifyHostname"),
        ("tsaExtensionOid=1.2.3\n", "tsaExtensionOid"),
    ] {
        for format in STAMPED {
            let refused = refused_before_the_token(format, &format!("{A_TSA}{declared}"));

            assert!(
                matches!(&refused, BridgeError::NotSupported(what) if what.contains(named)),
                "{format} {declared}: {refused}"
            );
        }
    }
}

#[test]
fn a_sha1_stamp_is_refused_even_if_the_signature_may_use_sha1() {
    let refused = Rades::at(|| AN_INSTANT)
        .presign(PreSignRequest {
            format: Format::Cades,
            operation: SignatureOperation::Sign,
            document_b64: &b64(A_DOCUMENT),
            algorithm: "SHA1withRSA",
            certificate_chain_b64: &a_chain_with(an_rsa_key()).b64(),
            extra_params: &format!("{A_TSA}tsaHashAlgorithm=SHA1\n"),
        })
        .expect_err("el sello no va con SHA-1");

    assert!(
        refused.to_string().contains("tsaHashAlgorithm=SHA1"),
        "{refused}"
    );
}

#[test]
fn without_anyone_to_call_the_tsa_a_stamp_is_refused_before_the_token() {
    let refused = presigned(
        &Rades::at(|| AN_INSTANT),
        &a_chain_with(an_rsa_key()),
        Format::Cades,
        A_TSA,
    )
    .expect_err("no hay quien llame a la TSA");

    assert!(refused.to_string().contains("TSA"), "{refused}");
}

#[test]
fn policy_commitment_roles_location_and_stamp_go_together() {
    for format in [Format::Cades, Format::CadesAsicS] {
        let declared = format!(
            "{A_POLICY}{A_TSA}commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
             signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n"
        );

        let signed = postsigned(&FakeTsa::that(Conduct::Stamps), format, &declared).expect("sale");

        let signer = only_signer(&cms_in(format, &signed));
        assert!(signer.signature_policy().is_some(), "{format}");
        assert_eq!(signer.commitment_types().len(), 1, "{format}");
        assert!(signer.signer_attributes().is_some(), "{format}");
        assert!(signer.signer_location().is_some(), "{format}");
        assert_eq!(signer.signature_time_stamps().len(), 1, "{format}");
    }
}

const SECRETS: [&str; 5] = [
    "alicia",
    "la-de-la-url",
    "la-de-tsaPwd",
    "la-del-p12",
    "token-en-la-url",
];

fn assert_tells_no_secret(shown: &str) {
    for secret in SECRETS {
        assert!(!shown.contains(secret), "sale «{secret}» en {shown}");
    }
}

const WITH_CREDENTIALS: &str =
    "tsaURL=https\\://alicia\\:la-de-la-url@tsa.example/sello?clave\\=token-en-la-url\n";

#[test]
fn a_failure_after_the_token_names_the_tsa_and_none_of_its_credentials() {
    for login in ["", "tsaUsr=alicia\ntsaPwd=la-de-tsaPwd\n"] {
        for conduct in [
            Conduct::Refuses,
            Conduct::DoesNotAnswer,
            Conduct::AnswersAWebPage,
        ] {
            let failure = postsigned(
                &FakeTsa::that(conduct),
                Format::Cades,
                &format!("{WITH_CREDENTIALS}{login}"),
            )
            .expect_err("sin sello no hay firma");

            assert!(
                failure.to_string().contains("https://tsa.example"),
                "{failure}"
            );
            assert_tells_no_secret(&format!("{failure} {failure:?}"));
        }
    }
}

#[test]
fn a_refusal_before_the_token_tells_no_credential() {
    for declared in [
        "tsaURL=alicia\\:la-de-la-url@tsa.example\n",
        "tsaURL=ftp\\://alicia\\:la-de-la-url@tsa.example\n",
        "tsaPwd=la-de-tsaPwd\n",
        "tsaUsr=alicia\ntsaPwd=la-de-tsaPwd\ntsaSslPkcs12FilePassword=la-del-p12\n",
        "tsaUsr=alicia\ntsaPwd=la-de-tsaPwd\ntsaSslKeyStorePassword=la-del-p12\n",
        "tsaUsr=alicia\ntsaPwd=la-de-tsaPwd\ntsaPolicy=x\n",
    ] {
        let refused =
            refused_before_the_token(Format::Cades, &format!("{WITH_CREDENTIALS}{declared}"));

        assert_tells_no_secret(&format!("{refused} {refused:?}"));
    }
}

#[test]
fn the_debug_of_what_carries_the_session_tells_no_credential() {
    let declared = format!("{WITH_CREDENTIALS}tsaUsr=alicia\ntsaPwd=la-de-tsaPwd\n");
    let chain = a_chain_with(an_rsa_key());
    let request = PreSignRequest {
        format: Format::Cades,
        operation: SignatureOperation::Sign,
        document_b64: "",
        algorithm: ALGORITHM,
        certificate_chain_b64: "",
        extra_params: &declared,
    };
    let rades = Rades::at(|| AN_INSTANT).stamping_with(Some(FakeTsa::that(Conduct::Stamps)));

    let presigned = presigned(&rades, &chain, Format::Cades, &declared).expect("la prefirma sale");

    assert!(
        presigned.session().contains("la-de-tsaPwd"),
        "la contraseña viaja en la sesión"
    );
    let sealed = presigned
        .sealed_with(presigned.invented_signatures(), presigned.stamp())
        .expect("el sello de sesión vuelve intacto");
    let postsign = PostSignRequest {
        format: Format::Cades,
        document_b64: "",
        certificate_chain_b64: "",
        sealed: &sealed,
    };
    assert_tells_no_secret(&format!(
        "{request:?} {presigned:?} {sealed:?} {postsign:?}"
    ));
}
