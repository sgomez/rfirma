//! `sign -password-fd` con el binario y un pipe real heredado como descriptor 3, que solo existe en Unix.

use crate::support::command_line::*;
use crate::support::secret_pipe::rfirma_with_the_secret_on_descriptor_3;
use std::process::Output;

fn the_rfirma_binary_signing_on_the_card(home: &Path, pin_on_fd_3: &str) -> (Output, PathBuf) {
    let input = home.join("documento.pdf");
    std::fs::write(&input, a_one_page_pdf()).expect("el PDF deberia escribirse");
    let output = home.join("firmado.pdf");
    let mut rfirma = rfirma_with_the_secret_on_descriptor_3(pin_on_fd_3);
    rfirma
        .arg("sign")
        .arg("-i")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .args(["-alias", CARD_ACTIVE])
        .args(["-store", &format!("pkcs11:{}", the_card_module().display())])
        .args(["-password-fd", "3"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_DATA_HOME", home.join("data"));
    let finished = rfirma.output().expect("el binario rfirma deberia lanzarse");
    (finished, output)
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn the_rfirma_binary_signs_on_the_test_token_with_the_pin_from_a_real_pipe() {
    let home = tempfile::tempdir().expect("deberia poder crearse un directorio temporal");

    let (finished, output) = the_rfirma_binary_signing_on_the_card(home.path(), KIT_PASSWORD);

    let stderr = String::from_utf8_lossy(&finished.stderr);
    assert_eq!(finished.status.code(), Some(SUCCEEDED), "{stderr}");
    assert!(finished.stdout.is_empty(), "{stderr}");
    let signed = std::fs::read(&output).expect("la firma deberia estar en -o");
    assert_eq!(
        verdict_of(&the_roots_under(home.path()), &signed),
        SignatureVerdict::Valid
    );
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn the_rfirma_binary_fails_when_the_pin_from_the_pipe_is_wrong_and_does_not_ask_again() {
    let home = tempfile::tempdir().expect("deberia poder crearse un directorio temporal");

    let (finished, output) = the_rfirma_binary_signing_on_the_card(home.path(), "0000\n");

    assert_eq!(finished.status.code(), Some(FAILED));
    assert!(!output.exists());
}
