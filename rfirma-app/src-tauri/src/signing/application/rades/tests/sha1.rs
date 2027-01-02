use ::rades::cades::DecodedSignature;
use ::rades::ObjectIdentifier;

use super::{a_chain_with, an_ec_key, an_rsa_key, completed, openssl_verifies, Chain, A_DOCUMENT};
use crate::signing::domain::bridge::{BridgeError, Format, SignatureOperation};

const SHA1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.14.3.2.26");

fn signed(
    format: Format,
    chain: &Chain,
    document: &[u8],
    algorithm: &str,
    extra_params: &str,
) -> Result<Vec<u8>, BridgeError> {
    let sign = SignatureOperation::Sign;
    completed(format, sign, chain, document, algorithm, extra_params)
}

fn decoded(signature: &[u8]) -> DecodedSignature {
    ::rades::cades::decode(signature).expect("rades lee la firma")
}

#[test]
fn cades_and_cms_are_signed_with_sha1_with_rsa_and_ec_keys_and_openssl_verifies_them() {
    let rsa = a_chain_with(an_rsa_key());
    let ec = a_chain_with(an_ec_key());

    for (chain, algorithm) in [(&rsa, "SHA1withRSA"), (&ec, "SHA1withECDSA")] {
        for (format, extra_params) in [
            (Format::Cades, "mode=implicit\n"),
            (Format::Cades, "mode=explicit\n"),
            (Format::Cms, "mode=implicit\n"),
        ] {
            let what = format!("{format} {algorithm} {extra_params}");

            let signature =
                signed(format, chain, A_DOCUMENT, algorithm, extra_params).expect(&what);

            let detached = extra_params.contains("explicit").then_some(A_DOCUMENT);
            let content = openssl_verifies(&signature, detached);
            assert!(detached.is_some() || content == A_DOCUMENT, "{what}");
            let signature = decoded(&signature);
            let signer = &signature.signers()[0];
            assert_eq!(signer.digest_algorithm().oid(), SHA1, "{what}");
            assert!(signer.signing_certificate().is_some(), "{what}");
        }
    }
}

#[test]
fn a_cms_with_sha256_is_still_a_bare_one_without_cades_attributes() {
    let chain = a_chain_with(an_rsa_key());

    let signature =
        signed(Format::Cms, &chain, A_DOCUMENT, "SHA256withRSA", "").expect("la firma sale");

    assert!(decoded(&signature).signers()[0]
        .signing_certificate()
        .is_none());
}

#[test]
fn only_a_cms_with_sha1_admits_the_keys_of_cades() {
    let chain = a_chain_with(an_rsa_key());
    let declared = "contentTypeOid=1.2.840.113549.1.7.1\n";

    signed(Format::Cms, &chain, A_DOCUMENT, "SHA1withRSA", declared).expect("sale como CAdES");
    let refused = signed(Format::Cms, &chain, A_DOCUMENT, "SHA256withRSA", declared)
        .expect_err("el CMS básico no lleva content-hints");

    assert!(
        matches!(&refused, BridgeError::NotSupported(what) if what == "contentTypeOid"),
        "{refused}"
    );
}

#[test]
fn a_sha1_precalculated_hash_is_signed_with_a_sha1_signature() {
    let chain = a_chain_with(an_rsa_key());

    let signature = signed(
        Format::Cades,
        &chain,
        &openssl::sha::sha1(A_DOCUMENT),
        "SHA1withRSA",
        "precalculatedHashAlgorithm=SHA-1\n",
    )
    .expect("la huella es la de la firma");

    assert_eq!(decoded(&signature).content(), None);
    openssl_verifies(&signature, Some(A_DOCUMENT));
}

#[test]
fn a_cms_with_sha1_carries_the_roles_and_the_location_the_site_declares() {
    let chain = a_chain_with(an_rsa_key());

    let signature = signed(
        Format::Cms,
        &chain,
        A_DOCUMENT,
        "SHA1withRSA",
        "signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n",
    )
    .expect("sale como CAdES");

    let signature = decoded(&signature);
    let signer = &signature.signers()[0];
    assert!(signer.signer_attributes().is_some());
    assert!(signer.signer_location().is_some());
}
