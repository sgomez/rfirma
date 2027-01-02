//! Pruebas de integración del CMS y el CAdES firmados con rades contra el token, validado por el puente y por openssl (ADR-0001, ADR-0014).

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine;
use rfirma_lib::identity::adapters::pkcs11;
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::identity::domain::certificate::TokenCertificate;
use rfirma_lib::identity::domain::protected_secret::ProtectedSecret;
use rfirma_lib::signing::adapters::tsa::HttpTimestampAuthority;
use rfirma_lib::signing::application::cycle::{self, CycleError, SigningRequest};
use rfirma_lib::signing::application::rades::Rades;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation};
use rfirma_lib::signing::domain::document_signatures::{DocumentSignature, Validity};
use rfirma_lib::signing::domain::{AdmissibleDocument, SignatureConfig, Waivers};

use crate::support::native_cycle::{
    a_cycle_signed_by, bridge, certificate_labelled, ecdsa_composed_for_the_ec_certificate,
    openssl_cms_finds_no_content_in, openssl_cms_verify, signing_certificate,
    the_original_validator_accepts, write_to_target, ACTIVE_EC, CHALLENGE, PIN,
};

pub(crate) const IMPLICIT: [(&str, &str); 1] = [("mode", "implicit")];

pub(crate) fn a_rades_signed_by(
    format: Format,
    certificate: &TokenCertificate,
    algorithm: SignatureAlgorithm,
    declared: &[(&str, &str)],
) -> Vec<u8> {
    let sign = SignatureOperation::Sign;
    a_rades_cycle(format, sign, CHALLENGE, certificate, algorithm, declared)
}

pub(crate) fn a_rades_cycle(
    format: Format,
    operation: SignatureOperation,
    document: &[u8],
    certificate: &TokenCertificate,
    algorithm: SignatureAlgorithm,
    declared: &[(&str, &str)],
) -> Vec<u8> {
    a_rades_cycle_that_may_fail(
        format,
        operation,
        document,
        certificate,
        algorithm,
        declared,
    )
    .expect("rades postfirma")
}

/// El mismo ciclo, con el fallo de la postfirma contado; la TSA se llama por HTTP de verdad.
pub(crate) fn a_rades_cycle_that_may_fail(
    format: Format,
    operation: SignatureOperation,
    document: &[u8],
    certificate: &TokenCertificate,
    algorithm: SignatureAlgorithm,
    declared: &[(&str, &str)],
) -> Result<Vec<u8>, CycleError> {
    let rades = Rades::on_the_system_clock().stamping_with(Some(Arc::new(HttpTimestampAuthority)));
    let chain = certificate.chain();
    let reference = certificate.reference().clone();
    let config = SignatureConfig {
        placement: None,
        layer2_text: Some(String::new()),
        rubric_image: None,
        allow_unregistered_signatures: false,
        always_create_revision: false,
    };
    let from_the_site: BTreeMap<String, String> = declared
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();

    let cycle = cycle::presign(
        &rades,
        SigningRequest {
            format,
            algorithm,
            operation,
            document: AdmissibleDocument::check_for(format, document, Waivers::NONE)
                .expect("el formato admite el documento"),
            chain: &chain,
            config: &config,
            from_the_site: &from_the_site,
            certificate: &reference,
        },
    )
    .expect("rades prefirma");
    let signature = cycle
        .sign_on_token(&pkcs11::RealToken, &ProtectedSecret::from_str(PIN))
        .expect("el token firma los atributos");
    cycle
        .postsign(&rades, signature, &cycle.seal_in_transit())
        .map(|completed| completed.into_signed_document())
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn an_implicit_rades_cms_with_the_rsa_certificate_validates_in_the_bridge_and_in_openssl() {
    let signed = a_rades_signed_by(
        Format::Cms,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &IMPLICIT,
    );
    let signature = write_to_target("rades-cms-implicito.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn an_explicit_rades_cms_is_detached_and_openssl_verifies_it_against_the_challenge() {
    let signed = a_rades_signed_by(
        Format::Cms,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &[("mode", "explicit")],
    );
    let signature = write_to_target("rades-cms-explicito.p7s", &signed);
    let challenge = write_to_target("rades-cms-reto.bin", CHALLENGE);

    openssl_cms_finds_no_content_in(&signature);
    assert_eq!(openssl_cms_verify(&signature, Some(&challenge)), CHALLENGE);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_rades_cms_with_the_ec_certificate_validates_in_the_bridge_and_in_openssl() {
    let certificate = certificate_labelled(ACTIVE_EC);
    let algorithm = ecdsa_composed_for_the_ec_certificate(&certificate);

    let signed = a_rades_signed_by(Format::Cms, &certificate, algorithm, &IMPLICIT);
    let signature = write_to_target("rades-cms-ecdsa.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn an_implicit_rades_cades_with_the_rsa_certificate_validates_in_the_bridge_and_in_openssl() {
    let signed = a_rades_signed_by(
        Format::Cades,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &IMPLICIT,
    );
    let signature = write_to_target("rades-cades-implicita.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn an_explicit_rades_cades_is_detached_and_openssl_verifies_it_against_the_challenge() {
    let signed = a_rades_signed_by(
        Format::Cades,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &[("mode", "explicit")],
    );
    let signature = write_to_target("rades-cades-explicita.p7s", &signed);
    let challenge = write_to_target("rades-cades-reto.bin", CHALLENGE);

    openssl_cms_finds_no_content_in(&signature);
    assert_eq!(openssl_cms_verify(&signature, Some(&challenge)), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_rades_cades_with_the_ec_certificate_validates_in_the_bridge_and_in_openssl() {
    let certificate = certificate_labelled(ACTIVE_EC);
    let algorithm = ecdsa_composed_for_the_ec_certificate(&certificate);

    let signed = a_rades_signed_by(Format::Cades, &certificate, algorithm, &IMPLICIT);
    let signature = write_to_target("rades-cades-ecdsa.p7s", &signed);

    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

pub(crate) const THE_AGE_POLICY: [(&str, &str); 4] = [
    ("policyIdentifier", "urn:oid:2.16.724.1.3.1.1.2.1.9"),
    ("policyIdentifierHash", "G7roucf600+f03r/o0bAOQ6WAs0="),
    (
        "policyIdentifierHashAlgorithm",
        "http://www.w3.org/2000/09/xmldsig#sha1",
    ),
    (
        "policyQualifier",
        "https://sede.administracion.gob.es/politica_de_firma_anexo_1.pdf",
    ),
];

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_rades_cades_under_the_age_policy_carries_the_policy_and_the_data_and_validates() {
    let signed = a_rades_signed_by(
        Format::Cades,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &[&THE_AGE_POLICY[..], &IMPLICIT].concat(),
    );
    let signature = write_to_target("rades-cades-politica-age.p7s", &signed);

    let decoded = rades::cades::decode(&signed).expect("rades lee su CAdES");
    assert_eq!(
        decoded.signers()[0].signature_policy(),
        Some(&rades::SignaturePolicy::Explicit(
            rades::ExplicitPolicy::age_v1_9()
        ))
    );
    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn rades_signs_with_sha1_and_the_bridge_and_openssl_accept_it() {
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let challenge = write_to_target("rades-sha1-reto.bin", CHALLENGE);

    for (key, certificate, algorithm) in [
        ("rsa", &rsa, SignatureAlgorithm::Sha1Rsa),
        ("ecdsa", &ec, SignatureAlgorithm::Sha1Ecdsa),
    ] {
        for (format, mode) in [
            (Format::Cades, "implicit"),
            (Format::Cades, "explicit"),
            (Format::Cms, "implicit"),
        ] {
            let signed = a_rades_signed_by(format, certificate, algorithm, &[("mode", mode)]);
            let name = format!("rades-sha1-{format:?}-{mode}-{key}.p7s");
            let signature = write_to_target(&name, &signed);

            let content = (mode == "explicit").then_some(challenge.as_path());
            assert_eq!(openssl_cms_verify(&signature, content), CHALLENGE, "{name}");
            the_original_validator_accepts(&signature);
        }
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_rades_cades_with_policy_commitment_roles_and_location_validates() {
    let declared = [
        &THE_AGE_POLICY[..],
        &IMPLICIT,
        &[
            ("commitmentTypeIndications", "1"),
            ("commitmentTypeIndication0Identifier", "1"),
            ("signerClaimedRoles", "Directora|Apoderada"),
            ("signatureProductionCity", "Sevilla"),
            ("signatureProductionCountry", "ES"),
            ("signatureProductionPostalCode", "41001"),
        ],
    ]
    .concat();

    let signed = a_rades_signed_by(
        Format::Cades,
        &signing_certificate(),
        SignatureAlgorithm::Sha256Rsa,
        &declared,
    );
    let signature = write_to_target("rades-cades-atributos.p7s", &signed);

    let decoded = rades::cades::decode(&signed).expect("rades lee su CAdES");
    let signer = &decoded.signers()[0];
    assert!(signer.signature_policy().is_some());
    assert_eq!(signer.commitment_types().len(), 1);
    assert!(signer.signer_attributes().is_some());
    assert!(signer.signer_location().is_some());
    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_rades_asic_s_holds_a_signature_the_bridge_and_openssl_accept_with_rsa_and_ec_keys() {
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let ecdsa = ecdsa_composed_for_the_ec_certificate(&ec);
    let challenge = write_to_target("rades-asic-s-reto.bin", CHALLENGE);

    for (key, certificate, algorithm) in [
        ("rsa", &rsa, SignatureAlgorithm::Sha256Rsa),
        ("ecdsa", &ec, ecdsa),
    ] {
        let container = a_rades_signed_by(Format::CadesAsicS, certificate, algorithm, &IMPLICIT);

        let container = rades::asic::Container::open(&container).expect("rades abre su ASiC-S");
        assert_eq!(container.data_objects()[0].content(), CHALLENGE, "{key}");
        let signature = write_to_target(
            &format!("rades-asic-s-{key}.p7s"),
            container.signature_files()[0].bytes(),
        );
        assert_eq!(
            openssl_cms_verify(&signature, Some(&challenge)),
            CHALLENGE,
            "{key}"
        );
        the_original_validator_accepts(&signature);
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn rades_cosigns_signatures_of_rades_and_of_the_bridge_and_both_judges_accept_every_signer() {
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let signers = [
        ("rsa", &rsa, SignatureAlgorithm::Sha256Rsa),
        ("ecdsa", &ec, SignatureAlgorithm::Sha256Ecdsa),
    ];
    let challenge = write_to_target("rades-cofirma-reto.bin", CHALLENGE);

    for (first_key, first_certificate, first_algorithm) in signers {
        for (format, mode) in [
            (Format::Cades, "implicit"),
            (Format::Cades, "explicit"),
            (Format::Cms, "implicit"),
        ] {
            let declared = [("mode", mode)];
            let of_rades = a_rades_signed_by(format, first_certificate, first_algorithm, &declared);
            let of_the_bridge = a_cycle_signed_by(
                first_certificate,
                PIN,
                format,
                first_algorithm,
                CHALLENGE,
                SignatureOperation::Sign,
                &declared,
            );
            for (engine, first) in [("rades", of_rades), ("puente", of_the_bridge)] {
                for (key, certificate, algorithm) in signers {
                    let cosigned = a_rades_cycle(
                        format,
                        SignatureOperation::Cosign,
                        &first,
                        certificate,
                        algorithm,
                        &declared,
                    );
                    let name =
                        format!("rades-cofirma-{format:?}-{mode}-{engine}-{first_key}-{key}.p7s");
                    let signature = write_to_target(&name, &cosigned);

                    let decoded = rades::cades::decode(&cosigned).expect("rades lee la cofirma");
                    assert_eq!(decoded.signers().len(), 2, "{name}");
                    let content = (mode == "explicit").then_some(challenge.as_path());
                    assert_eq!(openssl_cms_verify(&signature, content), CHALLENGE, "{name}");
                    the_original_validator_accepts(&signature);
                }
            }
        }
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn rades_cosigns_a_signature_of_autofirma_with_sha1_and_the_age_policy() {
    let first = include_bytes!("../../../../testdata/reference/cades-implicit.p7s");
    let challenge = include_bytes!("../../../../testdata/reference/challenge.bin");

    let cosigned = a_rades_cycle(
        Format::Cades,
        SignatureOperation::Cosign,
        first,
        &signing_certificate(),
        SignatureAlgorithm::Sha1Rsa,
        &THE_AGE_POLICY,
    );
    let signature = write_to_target("rades-cofirma-autofirma.p7s", &cosigned);

    assert_eq!(openssl_cms_verify(&signature, None), challenge);
    the_original_validator_accepts(&signature);
}

fn assert_every_one_is_valid(signatures: &[DocumentSignature], name: &str) {
    for signature in signatures {
        assert_eq!(
            signature.validity,
            Validity::Valid,
            "{name}: {:?}",
            signature.validity_reason
        );
        assert_every_one_is_valid(&signature.countersignatures, name);
    }
}

/// El puente lee válidos el firmante y cada una de sus contrafirmas, y openssl, el firmante.
pub(crate) fn both_judges_accept_every_countersignature(signed: &[u8], name: &str) {
    let signature = write_to_target(name, signed);
    let report = bridge()
        .previous_signatures(&base64::engine::general_purpose::STANDARD.encode(signed))
        .expect("el puente lee las firmas");
    assert_every_one_is_valid(report.signatures(), name);
    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE, "{name}");
    the_original_validator_accepts(&signature);
}

fn countersignatures_in(signers: &[rades::cades::Signer]) -> usize {
    signers
        .iter()
        .map(|signer| {
            signer.countersignatures().len() + countersignatures_in(signer.countersignatures())
        })
        .sum()
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn rades_countersigns_the_leafs_and_the_tree_of_signatures_of_rades_and_of_the_bridge() {
    let countersign = SignatureOperation::Countersign;
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let signers = [
        ("rsa", &rsa, SignatureAlgorithm::Sha256Rsa),
        ("ecdsa", &ec, SignatureAlgorithm::Sha256Ecdsa),
    ];

    for (first_key, first_certificate, first_algorithm) in signers {
        for format in [Format::Cades, Format::Cms] {
            let by_rades = |operation, document: &[u8]| {
                a_rades_cycle(
                    format,
                    operation,
                    document,
                    first_certificate,
                    first_algorithm,
                    &[("mode", "implicit")],
                )
            };
            let by_the_bridge = |operation, document: &[u8]| {
                a_cycle_signed_by(
                    first_certificate,
                    PIN,
                    format,
                    first_algorithm,
                    document,
                    operation,
                    &[("mode", "implicit")],
                )
            };
            let of_rades = by_rades(countersign, &by_rades(SignatureOperation::Sign, CHALLENGE));
            let of_the_bridge = by_the_bridge(
                countersign,
                &by_the_bridge(SignatureOperation::Sign, CHALLENGE),
            );
            for (engine, once) in [("rades", of_rades), ("puente", of_the_bridge)] {
                for (key, certificate, algorithm) in signers {
                    for (target, expected) in [("leafs", 2), ("tree", 3)] {
                        let countersigned = a_rades_cycle(
                            format,
                            countersign,
                            &once,
                            certificate,
                            algorithm,
                            &[("target", target)],
                        );
                        let name = format!(
                            "rades-contrafirma-{format:?}-{target}-{engine}-{first_key}-{key}.p7s"
                        );

                        let decoded =
                            rades::cades::decode(&countersigned).expect("rades lee la contrafirma");
                        assert_eq!(countersignatures_in(decoded.signers()), expected, "{name}");
                        both_judges_accept_every_countersignature(&countersigned, &name);
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn rades_countersigns_with_sha1_and_the_age_policy_and_both_judges_accept_it() {
    let certificate = signing_certificate();
    let first = a_rades_signed_by(
        Format::Cades,
        &certificate,
        SignatureAlgorithm::Sha256Rsa,
        &IMPLICIT,
    );

    let countersigned = a_rades_cycle(
        Format::Cades,
        SignatureOperation::Countersign,
        &first,
        &certificate,
        SignatureAlgorithm::Sha1Rsa,
        &THE_AGE_POLICY,
    );

    // Del lector del puente no se pide nada: da por rota cualquier firma SHA-1, también las suyas.
    let signature = write_to_target("rades-contrafirma-sha1.p7s", &countersigned);
    assert_eq!(openssl_cms_verify(&signature, None), CHALLENGE);
    the_original_validator_accepts(&signature);
}
