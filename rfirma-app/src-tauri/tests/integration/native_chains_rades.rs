//! Pruebas de integración de las cadenas de firma, cofirma y contrafirma con rades sobre firmas selladas, suyas y del puente (ADR-0001, ADR-0030).

use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation};

use crate::native_cycle_rades::{
    a_rades_cycle, both_judges_accept_every_countersignature, THE_AGE_POLICY,
};
use crate::support::fake_tsa::FakeTsa;
use crate::support::native_cycle::{
    a_cycle_signed_by, certificate_labelled, signing_certificate, ACTIVE_EC, CHALLENGE, PIN,
};

const WHAT_THE_SITE_DECLARES: [(&str, &str); 6] = [
    ("commitmentTypeIndications", "1"),
    ("commitmentTypeIndication0Identifier", "1"),
    ("signerClaimedRoles", "Directora|Apoderada"),
    ("signatureProductionCity", "Sevilla"),
    ("signatureProductionCountry", "ES"),
    ("signatureProductionPostalCode", "41001"),
];

/// El valor de firma de un firmante y sus sellos de tiempo.
type Sealed = (Vec<u8>, Vec<Vec<u8>>);

fn sealed_of(signers: &[rades::cades::Signer]) -> Vec<Sealed> {
    signers
        .iter()
        .flat_map(|signer| {
            let stamps = signer
                .signature_time_stamps()
                .iter()
                .map(|stamp| stamp.as_bytes().to_vec())
                .collect();
            let mut all = vec![(signer.signature_value().to_vec(), stamps)];
            all.extend(sealed_of(signer.countersignatures()));
            all
        })
        .collect()
}

fn sealed_in(signature: &[u8]) -> Vec<Sealed> {
    let decoded = rades::cades::decode(signature).expect("rades lee la firma");
    sealed_of(decoded.signers())
}

fn assert_kept(before: &[u8], after: &[u8], added: usize, name: &str) {
    let (before, after) = (sealed_in(before), sealed_in(after));
    assert_eq!(after.len(), before.len() + added, "{name}");
    for sealed in &before {
        assert!(after.contains(sealed), "{name}: cambia una firma anterior");
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_stamped_signature_of_rades_or_of_the_bridge_is_cosigned_and_countersigned_keeping_its_seal() {
    let tsa = FakeTsa::start("fake-tsa-rades-cadenas");
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let rsa = ("rsa", &rsa, SignatureAlgorithm::Sha256Rsa);
    let ec = ("ecdsa", &ec, SignatureAlgorithm::Sha256Ecdsa);
    let with_everything = [&THE_AGE_POLICY[..], &WHAT_THE_SITE_DECLARES].concat();

    for (format, declared) in [(Format::Cades, with_everything), (Format::Cms, Vec::new())] {
        let declared = [&declared[..], &[("mode", "implicit")]].concat();
        let stamped = [&declared[..], &[("tsaURL", tsa.url())]].concat();
        for ((first_key, first_certificate, first_algorithm), second) in [(rsa, ec), (ec, rsa)] {
            let (second_key, second_certificate, second_algorithm) = second;
            let sign = SignatureOperation::Sign;
            let of_rades = a_rades_cycle(
                format,
                sign,
                CHALLENGE,
                first_certificate,
                first_algorithm,
                &stamped,
            );
            let of_the_bridge = a_cycle_signed_by(
                first_certificate,
                PIN,
                format,
                first_algorithm,
                CHALLENGE,
                sign,
                &stamped,
            );

            for (engine, first) in [("rades", of_rades), ("puente", of_the_bridge)] {
                let name = format!("rades-cadena-{format:?}-{engine}-{first_key}-{second_key}");
                let [(_, stamps)] = &sealed_in(&first)[..] else {
                    panic!("{name}: la primera firma tiene un firmante");
                };
                assert_eq!(stamps.len(), 1, "{name}: la primera firma va sellada");

                let cosigned = a_rades_cycle(
                    format,
                    SignatureOperation::Cosign,
                    &first,
                    second_certificate,
                    second_algorithm,
                    &declared,
                );
                assert_kept(&first, &cosigned, 1, &name);
                both_judges_accept_every_countersignature(
                    &cosigned,
                    &format!("{name}-cofirma.p7s"),
                );

                let countersigned = a_rades_cycle(
                    format,
                    SignatureOperation::Countersign,
                    &cosigned,
                    second_certificate,
                    second_algorithm,
                    &declared,
                );
                assert_kept(&cosigned, &countersigned, 2, &name);
                both_judges_accept_every_countersignature(
                    &countersigned,
                    &format!("{name}-contrafirma.p7s"),
                );
            }
        }
    }
}
