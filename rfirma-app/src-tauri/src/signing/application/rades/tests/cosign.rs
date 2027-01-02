use ::rades::cades::{DecodedSignature, Signer, SigningCertificate};
use ::rades::ObjectIdentifier;

use super::cades::A_POLICY;
use super::{
    a_chain_with, an_ec_key, an_rsa_key, completed, contains, issued, openssl_verifies, presigned,
    Asked, Chain, Rades, AN_INSTANT, A_DOCUMENT, SIGN,
};
use crate::signing::domain::bridge::{
    BridgeError, DataRejection, Format, PreSignRequest, PreSignature, SignatureOperation,
};
use crate::signing::ports::Bridge;

const SHA1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.14.3.2.26");
const A_TSA_THAT_IS_NOT_A_URL: &str =
    "tsaURL=esto no es una URL\ntsaPolicy=x\ntsaPwd=secreto\ntsaOtra=1\n";
const MULTISIGNABLE: [Format; 2] = [Format::Cades, Format::Cms];

fn the_cosigner() -> Chain {
    let authority = issued("OTRA AC DE PRUEBAS", 3, an_rsa_key(), None);
    let signer = issued("COFIRMANTE DE PRUEBAS", 4, an_rsa_key(), Some(&authority));
    Chain { signer, authority }
}

fn signed(format: Format, algorithm: &str, extra_params: &str) -> Vec<u8> {
    completed(
        format,
        SignatureOperation::Sign,
        &a_chain_with(an_rsa_key()),
        A_DOCUMENT,
        algorithm,
        extra_params,
    )
    .expect("la primera firma sale")
}

fn cosigned_with(format: Format, signature: &[u8], algorithm: &str, extra_params: &str) -> Vec<u8> {
    completed(
        format,
        SignatureOperation::Cosign,
        &the_cosigner(),
        signature,
        algorithm,
        extra_params,
    )
    .expect("la cofirma sale")
}

fn refused(format: Format, signature: &[u8], algorithm: &str, extra_params: &str) -> BridgeError {
    Rades::at(|| AN_INSTANT)
        .presign(PreSignRequest {
            format,
            operation: SignatureOperation::Cosign,
            document_b64: &super::b64(signature),
            algorithm,
            certificate_chain_b64: &the_cosigner().b64(),
            extra_params,
        })
        .expect_err("la prefirma lo rechaza, antes del PIN")
}

fn completed_by(
    chain: &Chain,
    algorithm: &str,
    pending: ::rades::cades::PendingSignature,
) -> Vec<u8> {
    let value = super::token_signs(
        &chain.signer.key,
        algorithm,
        pending.data_to_sign()[0].bytes(),
    );
    pending
        .complete(&[::rades::SignatureValue::new(value)])
        .expect("fase 2")
}

fn decoded(signature: &[u8]) -> DecodedSignature {
    ::rades::cades::decode(signature).expect("rades lee la firma")
}

/// El firmante que la cofirma añade, tras comprobar que los anteriores siguen como estaban.
fn the_added_signer(before: &[u8], after: &[u8]) -> Signer {
    let (before, after) = (decoded(before), decoded(after));
    assert_eq!(after.signers().len(), before.signers().len() + 1);
    for earlier in before.signers() {
        assert!(
            after.signers().iter().any(|signer| {
                signer.signature_value() == earlier.signature_value()
                    && signer.signed_attributes() == earlier.signed_attributes()
            }),
            "un firmante anterior ha cambiado"
        );
    }
    after
        .signers()
        .iter()
        .find(|signer| {
            before
                .signers()
                .iter()
                .all(|earlier| earlier.signature_value() != signer.signature_value())
        })
        .cloned()
        .expect("hay un firmante nuevo")
}

#[test]
fn an_implicit_signature_gains_a_cades_signer_over_the_same_content() {
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "");

        let both = cosigned_with(format, &first, "SHA512withRSA", "");

        let added = the_added_signer(&first, &both);
        assert!(
            matches!(added.signing_certificate(), Some(SigningCertificate::V2(_))),
            "{format}"
        );
        assert_eq!(openssl_verifies(&both, None), A_DOCUMENT, "{format}");
    }
}

#[test]
fn an_ec_signature_is_cosigned_with_an_ec_key() {
    let chain = a_chain_with(an_ec_key());
    let ask = |operation, document: &[u8]| {
        completed(
            Format::Cades,
            operation,
            &chain,
            document,
            "SHA256withECDSA",
            "",
        )
        .expect("sale")
    };
    let first = ask(SignatureOperation::Sign, A_DOCUMENT);

    let both = ask(SignatureOperation::Cosign, &first);

    assert_eq!(decoded(&both).signers().len(), 2);
    assert_eq!(openssl_verifies(&both, None), A_DOCUMENT);
}

#[test]
fn an_explicit_signature_alone_is_cosigned_into_another_explicit_one() {
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "mode=explicit\n");

        let both = cosigned_with(format, &first, "SHA256withRSA", "");

        the_added_signer(&first, &both);
        assert_eq!(decoded(&both).content(), None, "{format}");
        openssl_verifies(&both, Some(A_DOCUMENT));
    }
}

#[test]
fn the_digest_of_an_explicit_signature_comes_from_any_signer_that_has_the_algorithm() {
    let chain = a_chain_with(an_rsa_key());
    let sha256 = signed(Format::Cades, "SHA256withRSA", "mode=explicit\n");
    let sha512 = ::rades::cades::co_sign(
        &sha256,
        Some(::rades::cades::Content::Detached(A_DOCUMENT)),
        &::rades::Certificate::from_der(&chain.signer.der()).expect("certificado"),
        ::rades::SignatureAlgorithm::RsaPkcs1v15(::rades::DigestAlgorithm::Sha512),
        ::rades::SigningTime::from_unix_seconds(AN_INSTANT).expect("hora"),
        &::rades::cades::Options::default(),
    )
    .expect("fase 1");
    let mixed = completed_by(&chain, "SHA512withRSA", sha512);

    for algorithm in ["SHA256withRSA", "SHA512withRSA"] {
        let cosigned = cosigned_with(Format::Cades, &mixed, algorithm, "");

        assert_eq!(decoded(&cosigned).signers().len(), 3, "{algorithm}");
        the_added_signer(&mixed, &cosigned);
    }
}

#[test]
fn an_explicit_signature_without_the_digest_is_refused_before_the_token_naming_it() {
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "mode=explicit\n");

        let refused = refused(format, &first, "SHA512withRSA", "");

        assert!(
            matches!(
                &refused,
                BridgeError::DataRejected(DataRejection::SignWithoutData, what)
                    if what.contains("SHA-512")
            ),
            "{format}: {refused}"
        );
    }
}

#[test]
fn the_digest_of_a_countersignature_is_not_the_one_of_the_document() {
    let chain = a_chain_with(an_rsa_key());
    let first = signed(Format::Cades, "SHA256withRSA", "mode=explicit\n");
    let countersignature = ::rades::cades::countersign(
        &first,
        &[::rades::cades::SignerPath::signer(0)],
        &::rades::Certificate::from_der(&chain.signer.der()).expect("certificado"),
        ::rades::SignatureAlgorithm::RsaPkcs1v15(::rades::DigestAlgorithm::Sha512),
        ::rades::SigningTime::from_unix_seconds(AN_INSTANT).expect("hora"),
        &::rades::cades::Options::default(),
    )
    .expect("fase 1");
    let countersigned = completed_by(&chain, "SHA512withRSA", countersignature);

    let refused = refused(Format::Cades, &countersigned, "SHA512withRSA", "");

    assert!(
        matches!(
            refused,
            BridgeError::DataRejected(DataRejection::SignWithoutData, _)
        ),
        "{refused}"
    );
}

#[test]
fn what_is_not_a_signature_is_refused_as_such() {
    let refused = refused(Format::Cades, A_DOCUMENT, "SHA256withRSA", "");

    assert!(
        matches!(
            refused,
            BridgeError::DataRejected(DataRejection::NoSignData, _)
        ),
        "{refused}"
    );
}

#[test]
fn the_mode_is_admitted_and_the_signature_that_comes_decides_the_shape() {
    let implicit = signed(Format::Cades, "SHA256withRSA", "");
    let explicit = signed(Format::Cades, "SHA256withRSA", "mode=explicit\n");

    for mode in ["mode=implicit\n", "mode=explicit\n"] {
        let over_implicit = cosigned_with(Format::Cades, &implicit, "SHA256withRSA", mode);
        let over_explicit = cosigned_with(Format::Cades, &explicit, "SHA256withRSA", mode);

        assert_eq!(decoded(&over_implicit).content(), Some(A_DOCUMENT));
        assert_eq!(decoded(&over_explicit).content(), None);
    }
}

#[test]
fn sha1_and_every_attribute_go_together_in_a_cosignature() {
    let declared = format!(
        "{A_POLICY}commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=5\n\
         signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n"
    );
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "");

        let both = cosigned_with(format, &first, "SHA1withRSA", &declared);

        let added = the_added_signer(&first, &both);
        assert_eq!(added.digest_algorithm().oid(), SHA1);
        assert!(added.signature_policy().is_some());
        assert_eq!(added.commitment_types().len(), 1);
        assert!(added.signer_attributes().is_some());
        assert!(added.signer_location().is_some());
        assert_eq!(openssl_verifies(&both, None), A_DOCUMENT);
    }
}

#[test]
fn a_tsa_neither_stamps_nor_fails_a_cosignature() {
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "");

        let both = cosigned_with(format, &first, "SHA256withRSA", A_TSA_THAT_IS_NOT_A_URL);

        let added = the_added_signer(&first, &both);
        assert!(added.unsigned_attributes().is_empty());
    }
}

#[test]
fn the_keys_that_mean_nothing_in_a_cosignature_are_refused_with_their_name() {
    for format in MULTISIGNABLE {
        let first = signed(format, "SHA256withRSA", "");
        for (declared, named) in [
            ("target=leafs", "target"),
            (
                "precalculatedHashAlgorithm=SHA-256",
                "precalculatedHashAlgorithm",
            ),
            ("asicsFilename=a.txt", "asicsFilename"),
            ("allowSignLTSignature=true", "allowSignLTSignature=true"),
            ("signingCertificateV2=false", "signingCertificateV2=false"),
            ("mode=enveloped", "mode=enveloped"),
        ] {
            let refused = refused(format, &first, "SHA256withRSA", &format!("{declared}\n"));

            assert!(
                matches!(&refused, BridgeError::NotSupported(what) if what == named),
                "{format} {declared}: {refused}"
            );
        }
    }
}

#[test]
fn not_allowing_the_lt_signatures_is_the_default_and_is_admitted() {
    let first = signed(Format::Cades, "SHA256withRSA", "");

    let both = cosigned_with(
        Format::Cades,
        &first,
        "SHA256withRSA",
        "allowSignLTSignature=false\n",
    );

    the_added_signer(&first, &both);
}

pub(super) fn tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let length = u32::try_from(value.len()).expect("cabe").to_be_bytes();
    [&[tag, 0x84][..], &length, value].concat()
}

pub(super) fn header_and_length(der: &[u8]) -> (usize, usize) {
    if der[1] < 0x80 {
        return (2, usize::from(der[1]));
    }
    let header = 2 + usize::from(der[1] & 0x7f);
    let length = der[2..header]
        .iter()
        .fold(0, |length, byte| length << 8 | usize::from(*byte));
    (header, length)
}

/// Añade `extra` al final del elemento que está `depth` niveles abajo, siempre por el último hijo.
fn appended_at(der: &[u8], depth: usize, extra: &[u8]) -> Vec<u8> {
    let value = &der[header_and_length(der).0..];
    if depth == 0 {
        return tlv(der[0], &[value, extra].concat());
    }
    let mut last = 0;
    loop {
        let (header, length) = header_and_length(&value[last..]);
        if last + header + length == value.len() {
            break;
        }
        last += header + length;
    }
    let (kept, child) = value.split_at(last);
    tlv(
        der[0],
        &[kept, &appended_at(child, depth - 1, extra)].concat(),
    )
}

fn with_an_archive_time_stamp(signature: &[u8]) -> Vec<u8> {
    const SIGNER_INFO_DEPTH: usize = 4;
    const ARCHIVE_TIME_STAMP_V3: [u8; 8] = [0x06, 0x06, 0x04, 0x00, 0x8d, 0x45, 0x02, 0x04];
    let values = tlv(0x31, &tlv(0x30, &[]));
    let attribute = tlv(0x30, &[&ARCHIVE_TIME_STAMP_V3[..], &values].concat());
    appended_at(signature, SIGNER_INFO_DEPTH, &tlv(0xa1, &attribute))
}

#[test]
fn a_signature_with_an_archive_time_stamp_is_refused_before_the_token_saying_so() {
    for declared in ["", "mode=explicit\n"] {
        let archived =
            with_an_archive_time_stamp(&signed(Format::Cades, "SHA256withRSA", declared));
        assert_eq!(
            decoded(&archived).signers()[0].unsigned_attributes().len(),
            1
        );

        let refused = refused(Format::Cades, &archived, "SHA256withRSA", "");

        assert!(
            matches!(&refused, BridgeError::NotSupported(what) if what.contains("sello de archivo")),
            "{refused}"
        );
    }
}

#[test]
fn an_operation_changed_after_the_presign_is_refused_by_the_postsign() {
    let chain = a_chain_with(an_rsa_key());
    let rades = Rades::at(|| AN_INSTANT);
    let honest = presigned(&rades, &chain, &SIGN).expect("prefirma");
    let altered = PreSignature {
        session: honest
            .session()
            .replace(r#""operation":"sign""#, r#""operation":"cosign""#),
        ..honest.clone()
    };
    assert_ne!(altered.session(), honest.session());

    let refused = super::postsigned(&rades, &chain, &altered, SIGN.algorithm, A_DOCUMENT)
        .expect_err("la sesión no es la que se selló");

    assert!(
        refused.to_string().contains("no es la que selló"),
        "{refused}"
    );
}

#[test]
fn the_certificates_of_the_cosigner_go_in_as_they_do_in_a_signature() {
    let cosigner = the_cosigner();
    let first = signed(Format::Cades, "SHA256withRSA", "");
    let ask = |extra_params| {
        completed(
            Format::Cades,
            SignatureOperation::Cosign,
            &cosigner,
            &first,
            "SHA256withRSA",
            extra_params,
        )
        .expect("la cofirma sale")
    };

    assert!(contains(&ask(""), &cosigner.authority.der()));
    assert!(!contains(
        &ask("includeOnlySignningCertificate=true\n"),
        &cosigner.authority.der()
    ));
}

#[test]
fn a_cms_is_not_countersigned_by_rades() {
    let chain = a_chain_with(an_rsa_key());
    let refused = presigned(
        &Rades::at(|| AN_INSTANT),
        &chain,
        &Asked {
            operation: SignatureOperation::Countersign,
            ..SIGN
        },
    )
    .expect_err("rades todavía no contrafirma");

    assert!(
        matches!(
            refused,
            BridgeError::UnsupportedOperation(Format::Cms, SignatureOperation::Countersign)
        ),
        "{refused}"
    );
}
