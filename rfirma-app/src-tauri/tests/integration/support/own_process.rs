//! Relanza una prueba sola en un proceso suyo, para las que miden el proceso entero.

use std::process::Command;

const ALREADY_ALONE: &str = "RFIRMA_TEST_ALONE_IN_ITS_PROCESS";

/// Corre `body` en un proceso hijo en el que no hay más prueba que `test`, que se nombra con su ruta desde la raíz del binario.
pub fn alone_in_its_process(test: &str, body: impl FnOnce()) {
    if std::env::var_os(ALREADY_ALONE).is_some() {
        body();
        return;
    }

    let executable = std::env::current_exe().expect("debería haber ejecutable");
    let output = Command::new(executable)
        .args([test, "--exact", "--include-ignored", "--nocapture"])
        .env(ALREADY_ALONE, "1")
        .output()
        .expect("el binario de pruebas debería relanzarse");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "{test} no ha pasado sola en su proceso ({}):\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
