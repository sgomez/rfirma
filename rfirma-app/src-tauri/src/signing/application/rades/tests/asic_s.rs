use ::rades::asic::Container;
use ::rades::ObjectIdentifier;
use x509_cert::der::{asn1::AnyRef, Decode};

use super::cades::{refused_with, A_POLICY};
use super::{
    a_chain_with, an_rsa_key, b64, openssl_verifies, presigned, token_signs, Asked, Chain, Rades,
    AN_INSTANT, A_DOCUMENT, SIGN,
};
use crate::signing::domain::bridge::{
    BridgeError, Format, PostSignRequest, PreSignRequest, SignatureOperation,
};
use crate::signing::ports::Bridge;

const ALGORITHM: &str = "SHA256withRSA";
const MIME_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("0.4.0.1733.2.1");

fn signed(
    chain: &Chain,
    document: &[u8],
    algorithm: &str,
    extra_params: &str,
) -> Result<Vec<u8>, BridgeError> {
    let rades = Rades::at(|| AN_INSTANT);
    let presigned = rades.presign(PreSignRequest {
        format: Format::CadesAsicS,
        operation: SignatureOperation::Sign,
        document_b64: &b64(document),
        algorithm,
        certificate_chain_b64: &chain.b64(),
        extra_params,
    })?;
    let signatures = presigned
        .signed_one_by_one(|pre| Ok::<_, ()>(token_signs(&chain.signer.key, algorithm, pre)))
        .expect("el token firma");
    let sealed = presigned
        .sealed_with(signatures, presigned.stamp())
        .expect("el sello vuelve intacto");
    rades.postsign(PostSignRequest {
        format: Format::CadesAsicS,
        document_b64: &b64(document),
        certificate_chain_b64: &chain.b64(),
        sealed: &sealed,
    })
}

struct Opened {
    name: String,
    content: Vec<u8>,
    signature: Vec<u8>,
}

fn opened(container: &[u8]) -> Opened {
    let container = Container::open(container).expect("rades abre su ASiC-S");
    let [data_object] = &container.data_objects()[..] else {
        panic!("un ASiC-S lleva un documento");
    };
    let [signature] = &container.signature_files()[..] else {
        panic!("un ASiC-S firmado lleva un fichero de firma");
    };
    Opened {
        name: data_object.name().to_owned(),
        content: data_object.content().to_vec(),
        signature: signature.bytes().to_vec(),
    }
}

fn an_asic_s(document: &[u8], extra_params: &str) -> Opened {
    let chain = a_chain_with(an_rsa_key());
    opened(&signed(&chain, document, ALGORITHM, extra_params).expect("el ASiC-S sale"))
}

#[test]
fn the_container_holds_the_document_and_a_detached_signature_whatever_the_mode() {
    for extra_params in ["", "mode=implicit\n", "mode=explicit\n"] {
        let asic = an_asic_s(A_DOCUMENT, extra_params);

        assert_eq!(asic.content, A_DOCUMENT, "{extra_params}");
        let decoded = ::rades::cades::decode(&asic.signature).expect("rades lee la firma");
        assert_eq!(decoded.content(), None, "{extra_params}");
        openssl_verifies(&asic.signature, Some(A_DOCUMENT));
    }
}

#[test]
fn asics_filename_names_the_document() {
    let asic = an_asic_s(A_DOCUMENT, "asicsFilename=informe final.pdf\n");

    assert_eq!(asic.name, "informe final.pdf");
}

#[test]
fn without_asics_filename_the_document_is_named_as_autofirma_does() {
    let cases: [(&[u8], &str); 3] = [
        (b"%PDF-1.7\n", "dataobject.pdf"),
        (b"<?xml version=\"1.0\"?><raiz/>", "dataobject.xml"),
        (b"\x00\x01\x02 sin tipo", "dataobject.bin"),
    ];

    for (document, expected) in cases {
        assert_eq!(an_asic_s(document, "").name, expected);
    }
}

fn refused(extra_params: &str) -> BridgeError {
    let chain = a_chain_with(an_rsa_key());
    signed(&chain, A_DOCUMENT, ALGORITHM, extra_params).expect_err("rades lo rechaza")
}

#[test]
fn a_name_rades_does_not_admit_is_refused_before_the_token_with_the_key() {
    for name in [
        "",
        "carpeta/acta.pdf",
        "../acta.pdf",
        "META-INF/acta.pdf",
        "mimetype",
    ] {
        let declared = format!("asicsFilename={name}");

        let refused = refused(&format!("{declared}\n"));

        assert!(
            matches!(&refused, BridgeError::NotSupported(what) if *what == declared),
            "{declared}: {refused}"
        );
    }
}

#[test]
fn a_precalculated_hash_is_refused_before_the_token_with_its_name() {
    let refused = refused("precalculatedHashAlgorithm=SHA-256\n");

    assert!(
        matches!(&refused, BridgeError::NotSupported(what) if what == "precalculatedHashAlgorithm"),
        "{refused}"
    );
}

fn mime_type_signed_in(asic: &Opened) -> String {
    let decoded = ::rades::cades::decode(&asic.signature).expect("rades lee la firma");
    let attribute = decoded.signers()[0]
        .signed_attribute(MIME_TYPE)
        .expect("mime-type");
    let value = AnyRef::from_der(&attribute.values()[0]).expect("DER");
    String::from_utf8(value.value().to_vec()).expect("UTF-8")
}

#[test]
fn the_mime_type_is_always_signed_and_comes_from_mime_type_or_else_from_the_bytes() {
    let cases: [(&[u8], &str, &str); 4] = [
        (b"%PDF-1.7\n", "", "application/pdf"),
        (b"\x00\x01\x02 sin tipo", "", "application/octet-stream"),
        (b"%PDF-1.7\n", "mimeType=text/csv\n", "text/csv"),
        (
            b"%PDF-1.7\n",
            "mimeType=text/csv\nincludeMimeTypeAttribute=true\n",
            "text/csv",
        ),
    ];

    for (document, extra_params, expected) in cases {
        let asic = an_asic_s(document, extra_params);

        assert_eq!(mime_type_signed_in(&asic), expected, "{extra_params}");
    }
}

#[test]
fn it_is_signed_with_sha1_and_openssl_verifies_it() {
    let chain = a_chain_with(an_rsa_key());

    let asic = opened(&signed(&chain, A_DOCUMENT, "SHA1withRSA", "").expect("el ASiC-S sale"));

    openssl_verifies(&asic.signature, Some(A_DOCUMENT));
}

#[test]
fn policy_commitment_roles_and_location_go_together() {
    let declared = format!(
        "{A_POLICY}commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
         signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n"
    );

    let asic = an_asic_s(A_DOCUMENT, &declared);

    let decoded = ::rades::cades::decode(&asic.signature).expect("rades lee la firma");
    let signer = &decoded.signers()[0];
    assert!(signer.signature_policy().is_some());
    assert_eq!(signer.commitment_types().len(), 1);
    assert!(signer.signer_attributes().is_some());
    assert!(signer.signer_location().is_some());
    openssl_verifies(&asic.signature, Some(A_DOCUMENT));
}

#[test]
fn asics_filename_is_refused_in_the_other_formats_with_its_name() {
    for format in ["Cades", "Cms"] {
        let refused = match format {
            "Cades" => refused_with(SignatureOperation::Sign, ALGORITHM, "asicsFilename=a.pdf\n"),
            _ => presigned(
                &Rades::at(|| AN_INSTANT),
                &a_chain_with(an_rsa_key()),
                &Asked {
                    extra_params: "asicsFilename=a.pdf\n",
                    ..SIGN
                },
            )
            .expect_err("rades lo rechaza"),
        };

        assert!(
            matches!(&refused, BridgeError::NotSupported(what) if what == "asicsFilename"),
            "{format}: {refused}"
        );
    }
}

#[test]
fn an_asic_s_is_neither_cosigned_nor_countersigned_before_the_token() {
    for operation in [SignatureOperation::Cosign, SignatureOperation::Countersign] {
        let chain = a_chain_with(an_rsa_key());

        let refused = Rades::at(|| AN_INSTANT)
            .presign(PreSignRequest {
                format: Format::CadesAsicS,
                operation,
                document_b64: &b64(A_DOCUMENT),
                algorithm: ALGORITHM,
                certificate_chain_b64: &chain.b64(),
                extra_params: "",
            })
            .expect_err("el puente tampoco lo hace");

        assert!(
            matches!(
                refused,
                BridgeError::UnsupportedOperation(Format::CadesAsicS, asked) if asked == operation
            ),
            "{operation:?}: {refused}"
        );
    }
}
