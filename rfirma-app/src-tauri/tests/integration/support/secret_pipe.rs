//! El binario `rfirma` con el PIN en un pipe real heredado como descriptor 3.

use std::io::Write;
use std::process::Command;

use super::command_line::the_softhsm_configuration;

/// `sh` mueve el pipe al descriptor 3 porque un `pre_exec` obliga a `fork`, que en macOS se bloquea contra un `dlopen` de otra prueba.
pub fn rfirma_with_the_secret_on_descriptor_3(secret: &str) -> Command {
    let (reader, mut writer) = std::io::pipe().expect("deberia poder abrirse un pipe");
    writer
        .write_all(secret.as_bytes())
        .expect("el PIN deberia entrar en el pipe");

    let mut rfirma = Command::new("/bin/sh");
    rfirma
        .args(["-c", r#"exec "$0" "$@" 3<&0 0</dev/null"#])
        .arg(env!("CARGO_BIN_EXE_rfirma"))
        .stdin(reader);
    if let Some(configuration) = the_softhsm_configuration() {
        rfirma.env("SOFTHSM2_CONF", configuration);
    }
    rfirma
}
