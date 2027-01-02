//! Pruebas de integración del sello de tiempo de las firmas de rades contra una TSA de OpenSSL en el bucle local, y de que sus credenciales no salen (ADR-0030).

use std::path::Path;
use std::process::Command;

use base64::Engine;
use rfirma_lib::identity::domain::algorithm::SignatureAlgorithm;
use rfirma_lib::signing::domain::bridge::{Format, SignatureOperation};

use crate::native_cycle_rades::{a_rades_cycle_that_may_fail, a_rades_signed_by};
use crate::support::fake_tsa::{unreachable_url, FakeTsa};
use crate::support::native_cycle::{
    certificate_labelled, ecdsa_composed_for_the_ec_certificate, openssl_cms_verify,
    signing_certificate, the_original_validator_accepts, write_to_target, ACTIVE_EC, CHALLENGE,
};

const STAMPED: [Format; 3] = [Format::Cades, Format::Cms, Format::CadesAsicS];

fn openssl_verifies_the_stamp(tsa: &FakeTsa, token: &Path, signature_value: &Path) {
    let checked = Command::new("openssl")
        .args(["ts", "-verify", "-token_in", "-in"])
        .arg(token)
        .arg("-data")
        .arg(signature_value)
        .arg("-CAfile")
        .arg(tsa.certificate())
        .output()
        .expect("debería ejecutarse openssl ts");
    assert!(
        checked.status.success(),
        "openssl no acepta el sello: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn every_format_leaves_stamped_and_openssl_and_the_bridge_accept_the_stamp_and_the_signature() {
    let tsa = FakeTsa::start("fake-tsa-rades");
    let rsa = signing_certificate();
    let ec = certificate_labelled(ACTIVE_EC);
    let ecdsa = ecdsa_composed_for_the_ec_certificate(&ec);
    let challenge = write_to_target("rades-sello-reto.bin", CHALLENGE);

    for (key, certificate, algorithm) in [
        ("rsa", &rsa, SignatureAlgorithm::Sha256Rsa),
        ("ecdsa", &ec, ecdsa),
    ] {
        for format in STAMPED {
            let name = format!("rades-sello-{format:?}-{key}");

            let signed = a_rades_signed_by(
                format,
                certificate,
                algorithm,
                &[("mode", "implicit"), ("tsaURL", tsa.url())],
            );

            let (signature, content) = if format == Format::CadesAsicS {
                let container = rades::asic::Container::open(&signed).expect("se abre el ASiC-S");
                let signature = container.signature_files()[0].bytes().to_vec();
                (signature, Some(challenge.as_path()))
            } else {
                (signed, None)
            };
            let decoded = rades::cades::decode(&signature).expect("rades lee la firma");
            let signer = &decoded.signers()[0];
            let [stamp] = signer.signature_time_stamps() else {
                panic!("{name}: la firma lleva un sello");
            };
            openssl_verifies_the_stamp(
                &tsa,
                &write_to_target(&format!("{name}.tst"), stamp.as_bytes()),
                &write_to_target(&format!("{name}.bin"), signer.signature_value()),
            );
            let signature = write_to_target(&format!("{name}.p7s"), &signature);
            assert_eq!(openssl_cms_verify(&signature, content), CHALLENGE, "{name}");
            the_original_validator_accepts(&signature);
        }
    }
}

#[test]
#[ignore = "grada C con la feature rades: necesita el token y librfirma_crypto.so"]
fn a_signature_whose_tsa_does_not_answer_fails_without_telling_the_credentials() {
    let url = unreachable_url().replace("http://", "http://alicia:la-de-la-url@");
    for format in STAMPED {
        let failure = a_rades_cycle_that_may_fail(
            format,
            SignatureOperation::Sign,
            CHALLENGE,
            &signing_certificate(),
            SignatureAlgorithm::Sha256Rsa,
            &[
                ("tsaURL", &url),
                ("tsaUsr", "alicia"),
                ("tsaPwd", "la-de-tsaPwd"),
            ],
        )
        .expect_err("una firma que no se puede sellar no sale");

        let shown = format!("{failure} {failure:?}");
        assert!(shown.contains("http://127.0.0.1"), "{shown}");
        for secret in ["alicia", "la-de-la-url", "la-de-tsaPwd"] {
            assert!(!shown.contains(secret), "sale «{secret}»: {shown}");
        }
    }
}

#[test]
fn the_debug_report_tells_nothing_of_the_tsa_the_site_sent() {
    let properties = base64::engine::general_purpose::URL_SAFE
        .encode("tsaURL=https\\://a\\:la-de-la-url@tsa.example\ntsaPwd=la-de-tsaPwd\n");

    let report = Command::new(env!("CARGO_BIN_EXE_rfirma"))
        .arg("--debug-info")
        .arg(format!("afirma://sign?op=sign&properties={properties}"))
        .output()
        .expect("rfirma se ejecuta");

    let shown = format!(
        "{}{}",
        String::from_utf8_lossy(&report.stdout),
        String::from_utf8_lossy(&report.stderr)
    );
    assert!(shown.contains("rades: "), "no es el informe: {shown}");
    for secret in ["la-de-tsaPwd", "la-de-la-url", "tsa.example", &properties] {
        assert!(!shown.contains(secret), "sale «{secret}»: {shown}");
    }
}
