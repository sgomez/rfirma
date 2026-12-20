use super::*;

#[test]
fn a_command_that_panics_is_refused_with_an_internal_failure_without_the_message() {
    let refused: Result<(), Failure> =
        unless_it_panics(|| panic!("no se lee /home/persona/contrato.pdf"));

    let failure = refused.expect_err("una orden que entra en panico rechaza su llamada");
    assert_eq!(failure.situation, "internalFailure");
    assert!(
        !failure.detail.contains("contrato"),
        "el mensaje del panico no cruza a la ventana: {}",
        failure.detail
    );
    assert!(
        failure
            .detail
            .replace('\\', "/")
            .contains("crossing/panic/tests.rs:"),
        "cruzan el fichero y la linea del panico: {}",
        failure.detail
    );
}

#[test]
fn a_command_that_does_not_panic_answers_what_it_answers() {
    assert_eq!(unless_it_panics(|| Ok::<_, Failure>(7)), Ok(7));
    assert_eq!(
        unless_it_panics(|| Err::<(), _>(Failure::new("notAPdf", "no es un PDF"))),
        Err(Failure::new("notAPdf", "no es un PDF"))
    );
}
