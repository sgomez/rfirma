use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use ::rades::cades::{DecodedSignature, Signer, SigningCertificate};
use ::rades::validation::{Context, FindingKind, SignatureReport};
use ::rades::ObjectIdentifier;
use openssl::sha::sha256;

use super::cades::A_POLICY;
use super::cosign::{with_an_archive_time_stamp, A_TSA_THAT_IS_NOT_A_URL};
use super::{
    a_chain_with, an_ec_key, an_rsa_key, b64, completed, issued, openssl_verifies, token_signs,
    Chain, Rades, AN_INSTANT, A_DOCUMENT,
};
use crate::signing::domain::bridge::{
    BridgeError, DataRejection, Format, PostSignRequest, PreSignBlock, PreSignRequest,
    PreSignature, SignatureOperation,
};
use crate::signing::ports::Bridge;

const SHA1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.14.3.2.26");
const ALGORITHM: &str = "SHA256withRSA";
const MULTISIGNABLE: [Format; 2] = [Format::Cades, Format::Cms];

type Change = fn(&mut Vec<PreSignBlock>);

/// Un firmante con su propia serie: openssl busca el certificado por emisor y serie.
fn a_signer() -> Chain {
    static SERIAL: AtomicU32 = AtomicU32::new(10);
    let authority = issued("AC DE PRUEBAS", 1, an_rsa_key(), None);
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let signer = issued("FIRMANTE", serial, an_rsa_key(), Some(&authority));
    Chain { signer, authority }
}

fn done(
    format: Format,
    operation: SignatureOperation,
    chain: &Chain,
    document: &[u8],
    extra_params: &str,
) -> Vec<u8> {
    completed(format, operation, chain, document, ALGORITHM, extra_params).expect("sale")
}

fn countersigned(format: Format, signature: &[u8], extra_params: &str) -> Vec<u8> {
    let countersign = SignatureOperation::Countersign;
    done(format, countersign, &a_signer(), signature, extra_params)
}

fn signed(format: Format, extra_params: &str) -> Vec<u8> {
    let sign = SignatureOperation::Sign;
    let extra_params = format!("mode=implicit\n{extra_params}");
    done(format, sign, &a_signer(), A_DOCUMENT, &extra_params)
}

/// Dos firmantes, y el primero con una contrafirma.
fn a_tree(format: Format) -> Vec<u8> {
    let once = countersigned(format, &signed(format, ""), "");
    let cosign = SignatureOperation::Cosign;
    done(format, cosign, &a_signer(), &once, "")
}

fn presigned(
    format: Format,
    chain: &Chain,
    signature: &[u8],
    algorithm: &str,
    extra_params: &str,
) -> Result<PreSignature, BridgeError> {
    Rades::at(|| AN_INSTANT).presign(PreSignRequest {
        format,
        operation: SignatureOperation::Countersign,
        document_b64: &b64(signature),
        algorithm,
        certificate_chain_b64: &chain.b64(),
        extra_params,
    })
}

fn refused(format: Format, signature: &[u8], extra_params: &str) -> BridgeError {
    presigned(format, &a_signer(), signature, ALGORITHM, extra_params)
        .expect_err("la prefirma lo rechaza, antes del PIN")
}

/// La postfirma de una prefirma cuyos bloques firmados se cambian por el camino.
fn postsigned_with(
    chain: &Chain,
    signature: &[u8],
    presigned: &PreSignature,
    change: impl FnOnce(&mut Vec<PreSignBlock>),
) -> Result<Vec<u8>, BridgeError> {
    let mut altered = presigned.clone();
    change(&mut altered.blocks);
    let signatures = altered
        .signed_one_by_one(|pre| Ok::<_, ()>(token_signs(&chain.signer.key, ALGORITHM, pre)))
        .expect("el token firma");
    let sealed = altered
        .sealed_with(signatures, presigned.stamp())
        .expect("el sello vuelve intacto");
    Rades::at(|| AN_INSTANT).postsign(PostSignRequest {
        format: Format::Cades,
        document_b64: &b64(signature),
        certificate_chain_b64: &chain.b64(),
        sealed: &sealed,
    })
}

fn decoded(signature: &[u8]) -> DecodedSignature {
    ::rades::cades::decode(signature).expect("rades lee la firma")
}

fn nodes_of(signers: &[Signer]) -> Vec<&Signer> {
    signers
        .iter()
        .flat_map(|signer| {
            let mut nodes = vec![signer];
            nodes.extend(nodes_of(signer.countersignatures()));
            nodes
        })
        .collect()
}

/// Por cada firmante de antes y si era hoja, las contrafirmas que ha ganado; de paso, que siga como estaba.
fn gained(before: &[u8], after: &[u8]) -> Vec<(bool, usize)> {
    let (before, after) = (decoded(before), decoded(after));
    let after = nodes_of(after.signers());
    nodes_of(before.signers())
        .into_iter()
        .map(|earlier| {
            let now = after
                .iter()
                .find(|node| node.signature_value() == earlier.signature_value())
                .expect("el valor de firma de un firmante anterior se conserva");
            assert_eq!(now.signed_attributes(), earlier.signed_attributes());
            (
                earlier.countersignatures().is_empty(),
                now.countersignatures().len() - earlier.countersignatures().len(),
            )
        })
        .collect()
}

fn assert_sound(reports: &[SignatureReport]) {
    for report in reports {
        for finding in report.findings() {
            assert!(
                !matches!(
                    finding.kind(),
                    FindingKind::SigCryptoFailure
                        | FindingKind::HashFailure { .. }
                        | FindingKind::FormatFailure { .. }
                        | FindingKind::NoSigningCertificateFound
                ),
                "{finding:?}"
            );
        }
        assert_sound(report.countersignatures());
    }
}

/// Cada firmante y cada contrafirma firma lo que dice firmar.
fn assert_every_signer_verifies(signature: &[u8]) {
    let context = Context::new(Duration::from_secs(AN_INSTANT));
    assert_sound(decoded(signature).validate(&context).signatures());
}

#[test]
fn the_leafs_are_the_signers_without_countersignatures() {
    for format in MULTISIGNABLE {
        let tree = a_tree(format);

        let after = countersigned(format, &tree, "target=leafs\n");

        assert_eq!(gained(&tree, &after).len(), 3, "{format}");
        for (is_leaf, countersignatures) in gained(&tree, &after) {
            assert_eq!(countersignatures, usize::from(is_leaf), "{format}");
        }
        assert_every_signer_verifies(&after);
        assert_eq!(openssl_verifies(&after, None), A_DOCUMENT, "{format}");
    }
}

#[test]
fn the_tree_is_every_signer_and_every_countersignature() {
    for format in MULTISIGNABLE {
        let tree = a_tree(format);

        let after = countersigned(format, &tree, "target=tree\n");

        let each: Vec<usize> = gained(&tree, &after).iter().map(|(_, n)| *n).collect();
        assert_eq!(each, [1, 1, 1], "{format}");
        assert_every_signer_verifies(&after);
        assert_eq!(openssl_verifies(&after, None), A_DOCUMENT, "{format}");
    }
}

#[test]
fn without_a_target_or_with_an_empty_one_the_leafs_are_countersigned() {
    let tree = a_tree(Format::Cades);

    for declared in ["", "target=\n", "target=\\ \n"] {
        let after = countersigned(Format::Cades, &tree, declared);

        for (is_leaf, countersignatures) in gained(&tree, &after) {
            assert_eq!(countersignatures, usize::from(is_leaf), "{declared:?}");
        }
    }
}

#[test]
fn the_case_of_the_target_does_not_matter() {
    let tree = a_tree(Format::Cades);

    for (declared, blocks) in [("target=LeafS\n", 2), ("target=TREE\n", 3)] {
        let presigned = presigned(Format::Cades, &a_signer(), &tree, ALGORITHM, declared)
            .expect("la prefirma sale");

        assert_eq!(presigned.blocks().len(), blocks, "{declared}");
    }
}

#[test]
fn an_unknown_target_is_refused_before_the_token_with_its_value() {
    for format in MULTISIGNABLE {
        let refused = refused(format, &signed(format, ""), "target=signers\n");

        assert!(
            matches!(&refused, BridgeError::NotSupported(what) if what == "target=signers"),
            "{format}: {refused}"
        );
    }
}

#[test]
fn the_blocks_of_two_equal_signers_share_the_digest_but_not_the_identifier() {
    let twice = a_signer();
    let first = done(
        Format::Cades,
        SignatureOperation::Sign,
        &twice,
        A_DOCUMENT,
        "",
    );
    let both = done(
        Format::Cades,
        SignatureOperation::Cosign,
        &twice,
        &first,
        "",
    );
    let signer = a_signer();

    let presigned = presigned(Format::Cades, &signer, &both, ALGORITHM, "").expect("prefirma");

    let [one, other] = presigned.blocks() else {
        panic!("un bloque por firmante: {:?}", presigned.blocks());
    };
    assert_eq!(one.pre_sign(), other.pre_sign());
    assert_ne!(one.id(), other.id());
    postsigned_with(&signer, &both, &presigned, |_| ()).expect("la postfirma los distingue");
}

#[test]
fn the_order_in_which_the_signed_blocks_come_back_does_not_matter() {
    let tree = a_tree(Format::Cades);
    let signer = a_signer();
    let presigned =
        presigned(Format::Cades, &signer, &tree, ALGORITHM, "target=tree\n").expect("prefirma");

    let in_order = postsigned_with(&signer, &tree, &presigned, |_| ()).expect("postfirma");
    let reversed =
        postsigned_with(&signer, &tree, &presigned, |blocks| blocks.reverse()).expect("postfirma");

    assert_eq!(reversed, in_order);
    assert_every_signer_verifies(&reversed);
}

#[test]
fn a_missing_an_extra_or_a_repeated_block_makes_the_postsign_fail() {
    let tree = a_tree(Format::Cades);
    let signer = a_signer();
    let presigned =
        presigned(Format::Cades, &signer, &tree, ALGORITHM, "target=tree\n").expect("prefirma");
    let changes: [(&str, Change); 5] = [
        ("falta uno", |blocks| {
            blocks.pop();
        }),
        ("no llega ninguno", Vec::clear),
        ("sobra uno", |blocks| {
            let mut extra = blocks[0].clone();
            extra.id = "otro".to_owned();
            blocks.push(extra);
        }),
        ("uno de más, repetido", |blocks| {
            blocks.push(blocks[0].clone());
        }),
        ("uno repetido en lugar de otro", |blocks| {
            blocks[1] = blocks[0].clone();
        }),
    ];

    for (what, change) in changes {
        postsigned_with(&signer, &tree, &presigned, change)
            .expect_err(&format!("{what} y la postfirma falla"));
    }
}

#[test]
fn a_cms_gains_a_cades_countersignature() {
    let first = signed(Format::Cms, "");

    let after = countersigned(Format::Cms, &first, "");

    let decoded = decoded(&after);
    let added = &decoded.signers()[0].countersignatures()[0];
    assert!(matches!(
        added.signing_certificate(),
        Some(SigningCertificate::V2(_))
    ));
    assert_eq!(
        added.message_digest(),
        Some(&sha256(decoded.signers()[0].signature_value())[..])
    );
}

#[test]
fn an_explicit_signature_is_countersigned_without_its_document() {
    for format in MULTISIGNABLE {
        let first = signed(format, "mode=explicit\n");

        let after = countersigned(format, &first, "mode=implicit\n");

        assert_eq!(gained(&first, &after), [(true, 1)], "{format}");
        assert_eq!(decoded(&after).content(), None);
        openssl_verifies(&after, Some(A_DOCUMENT));
    }
}

#[test]
fn an_ec_key_countersigns() {
    let first = signed(Format::Cades, "");

    let after = completed(
        Format::Cades,
        SignatureOperation::Countersign,
        &a_chain_with(an_ec_key()),
        &first,
        "SHA256withECDSA",
        "",
    )
    .expect("la contrafirma sale");

    assert_eq!(gained(&first, &after), [(true, 1)]);
    assert_every_signer_verifies(&after);
}

#[test]
fn sha1_and_every_attribute_go_together_in_a_countersignature() {
    let declared = format!(
        "{A_POLICY}commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=5\n\
         signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n"
    );
    for format in MULTISIGNABLE {
        let after = completed(
            format,
            SignatureOperation::Countersign,
            &a_signer(),
            &signed(format, ""),
            "SHA1withRSA",
            &declared,
        )
        .expect("la contrafirma sale");

        let decoded = decoded(&after);
        let added = &decoded.signers()[0].countersignatures()[0];
        assert_eq!(added.digest_algorithm().oid(), SHA1, "{format}");
        assert!(added.signature_policy().is_some());
        assert_eq!(added.commitment_types().len(), 1);
        assert!(added.signer_attributes().is_some());
        assert!(added.signer_location().is_some());
        assert_every_signer_verifies(&after);
    }
}

#[test]
fn a_tsa_neither_stamps_nor_fails_a_countersignature() {
    for format in MULTISIGNABLE {
        let after = countersigned(format, &signed(format, ""), A_TSA_THAT_IS_NOT_A_URL);

        let decoded = decoded(&after);
        let signer = &decoded.signers()[0];
        assert!(signer.signature_time_stamps().is_empty(), "{format}");
        assert!(signer.countersignatures()[0]
            .unsigned_attributes()
            .is_empty());
    }
}

#[test]
fn the_keys_that_mean_nothing_in_a_countersignature_are_refused_with_their_name() {
    for format in MULTISIGNABLE {
        let first = signed(format, "");
        for (declared, named) in [
            ("contentTypeOid=1.2.3", "contentTypeOid"),
            ("contentDescription=algo", "contentDescription"),
            ("mimeType=text/plain", "mimeType"),
            (
                "includeMimeTypeAttribute=true",
                "includeMimeTypeAttribute=true",
            ),
            (
                "precalculatedHashAlgorithm=SHA-256",
                "precalculatedHashAlgorithm",
            ),
            ("asicsFilename=a.txt", "asicsFilename"),
            ("allowSignLTSignature=true", "allowSignLTSignature=true"),
            ("signingCertificateV2=false", "signingCertificateV2=false"),
            ("mode=enveloped", "mode=enveloped"),
        ] {
            let refused = refused(format, &first, &format!("{declared}\n"));

            assert!(
                matches!(&refused, BridgeError::NotSupported(what) if what == named),
                "{format} {declared}: {refused}"
            );
        }
    }
}

#[test]
fn saying_no_to_what_a_countersignature_does_not_do_is_admitted() {
    let first = signed(Format::Cades, "");

    let after = countersigned(
        Format::Cades,
        &first,
        "includeMimeTypeAttribute=false\nallowSignLTSignature=false\n",
    );

    assert_eq!(gained(&first, &after), [(true, 1)]);
}

#[test]
fn a_signature_with_an_archive_time_stamp_is_refused_before_the_token_saying_so() {
    let archived = with_an_archive_time_stamp(&signed(Format::Cades, ""));

    let refused = refused(Format::Cades, &archived, "");

    assert!(
        matches!(
            &refused,
            BridgeError::NotSupported(what)
                if what == "contrafirmar una firma con sello de archivo"
        ),
        "{refused}"
    );
}

#[test]
fn what_is_not_a_signature_is_refused_as_such() {
    let refused = refused(Format::Cades, A_DOCUMENT, "");

    assert!(
        matches!(
            refused,
            BridgeError::DataRejected(DataRejection::NoSignData, _)
        ),
        "{refused}"
    );
}
