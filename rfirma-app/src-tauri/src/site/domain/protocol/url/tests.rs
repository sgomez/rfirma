use super::*;
use crate::site::domain::protocol::codes::SafCode;

#[test]
fn the_launch_invocation_is_split_into_verb_and_parameters() {
    let url =
        AfirmaUrl::parse("afirma://websocket?ports=49152,50001,60123&v=4&jvc=3&idsession=abc123")
            .expect("la invocacion de arranque publicada deberia parsearse");

    assert_eq!(url.verb(), "websocket");
    assert_eq!(url.parameter("ports"), Some("49152,50001,60123"));
    assert_eq!(url.parameter("v"), Some("4"));
    assert_eq!(url.parameter("jvc"), Some("3"));
    assert_eq!(url.parameter("idsession"), Some("abc123"));
    assert_eq!(url.parameter("mcv"), None);
}

#[test]
fn a_url_without_query_is_still_a_verb() {
    let url = AfirmaUrl::parse("afirma://websocket").expect("un verbo suelto es valido");

    assert_eq!(url.verb(), "websocket");
    assert_eq!(url.parameter("ports"), None);
}

#[test]
fn trailing_slash_in_verb_is_normalized() {
    let ws = AfirmaUrl::parse("afirma://websocket/?ports=49152&idsession=abc123")
        .expect("websocket con barra final parsea");
    assert_eq!(ws.verb(), "websocket");
    assert_eq!(ws.parameter("ports"), Some("49152"));
    assert_eq!(ws.parameter("idsession"), Some("abc123"));

    let sign = AfirmaUrl::parse("afirma://sign/?op=sign&format=pades")
        .expect("sign con barra final parsea");
    assert_eq!(sign.verb(), "sign");
    assert_eq!(sign.parameter("op"), Some("sign"));
    assert_eq!(sign.parameter("format"), Some("pades"));

    let batch = AfirmaUrl::parse("afirma://batch/?op=batch").expect("batch con barra final parsea");
    assert_eq!(batch.verb(), "batch");
    assert_eq!(batch.parameter("op"), Some("batch"));

    let standalone = AfirmaUrl::parse("afirma://websocket/").expect("verbo suelto con barra final");
    assert_eq!(standalone.verb(), "websocket");
}

#[test]
fn the_scheme_is_compared_ignoring_case() {
    let url = AfirmaUrl::parse("AFIRMA://sign?op=sign").expect("el esquema no lleva mayusculas");

    assert_eq!(url.verb(), "sign");
}

#[test]
fn a_broken_url_is_still_recognised_as_coming_through_the_scheme() {
    assert!(AfirmaUrl::is_a_protocol_url(
        "AFIRMA://websocket?ports=51000"
    ));
    assert!(AfirmaUrl::is_a_protocol_url("afirma://"));
    assert!(
        AfirmaUrl::parse("afirma://").is_err(),
        "y sigue siendo rota: reconocer el esquema no es leerla"
    );
    assert!(!AfirmaUrl::is_a_protocol_url("/casa/documento.pdf"));
    assert!(!AfirmaUrl::is_a_protocol_url("afirma:/websocket"));
}

#[test]
fn anything_that_is_not_the_scheme_is_refused_as_a_parameter_error() {
    for url in [
        "https://sede.example/sign",
        "afirma:/websocket",
        "",
        "afirma://",
        "afirma:///",
        "afirma:///?op=sign",
    ] {
        let refusal = AfirmaUrl::parse(url).expect_err("no es una invocacion del protocolo");
        assert_eq!(refusal.code(), SafCode::Params, "con {url}");
    }
}

#[test]
fn a_pair_without_a_key_is_dropped_like_in_the_original() {
    let url = AfirmaUrl::parse("afirma://sign?=huerfano&op=sign&suelto").expect("parsea");

    assert_eq!(url.parameter("op"), Some("sign"));
    assert_eq!(url.parameter(""), None);
    assert_eq!(url.parameter("suelto"), None);
}

#[test]
fn a_repeated_key_keeps_the_last_value() {
    let url = AfirmaUrl::parse("afirma://websocket?v=3&v=4").expect("parsea");

    assert_eq!(url.parameter("v"), Some("4"));
}

#[test]
fn the_value_is_decoded_and_the_key_is_not() {
    let url = AfirmaUrl::parse("afirma://sign?a%20b=uno%20dos&c=m%C3%A1s").expect("parsea");

    assert_eq!(url.parameter("a%20b"), Some("uno dos"));
    assert_eq!(url.parameter("a b"), None);
    assert_eq!(url.parameter("c"), Some("más"));
}

#[test]
fn a_plus_becomes_a_space_because_url_decoder_says_so() {
    let url = AfirmaUrl::parse("afirma://sign?dat=a+b").expect("parsea");

    assert_eq!(url.parameter("dat"), Some("a b"));
}

#[test]
fn a_broken_escape_stays_literal_instead_of_sinking_the_invocation() {
    let url = AfirmaUrl::parse("afirma://sign?dat=100%&op=%ZZ&x=%4").expect("parsea");

    assert_eq!(url.parameter("dat"), Some("100%"));
    assert_eq!(url.parameter("op"), Some("%ZZ"));
    assert_eq!(url.parameter("x"), Some("%4"));
}

#[test]
fn an_empty_value_is_not_an_absent_parameter() {
    let url = AfirmaUrl::parse("afirma://websocket?idsession=").expect("parsea");

    assert_eq!(url.parameter("idsession"), Some(""));
}

#[test]
fn with_parameter_adds_or_replaces_without_touching_the_rest() {
    let url = AfirmaUrl::parse("afirma://sign?algorithm=SHA256withRSA")
        .expect("parsea")
        .with_parameter("dat", "recuperado-y-descifrado".to_owned());

    assert_eq!(url.parameter("dat"), Some("recuperado-y-descifrado"));
    assert_eq!(url.parameter("algorithm"), Some("SHA256withRSA"));

    let replaced = url.with_parameter("dat", "otro".to_owned());
    assert_eq!(replaced.parameter("dat"), Some("otro"));
}

#[test]
fn an_abridged_url_keeps_the_verb_and_the_short_parameters() {
    let url = AfirmaUrl::parse("afirma://sign?op=sign&format=PAdES&algorithm=SHA256withRSA")
        .expect("la operacion deberia parsearse");

    assert_eq!(
        url.abridged(),
        "afirma://sign?algorithm=SHA256withRSA&format=PAdES&op=sign"
    );
}

#[test]
fn an_abridged_url_replaces_a_long_value_with_its_size() {
    let document = "R".repeat(4096);
    let url = AfirmaUrl::parse(&format!("afirma://sign?op=sign&dat={document}"))
        .expect("la operacion deberia parsearse");

    assert_eq!(
        url.abridged(),
        "afirma://sign?dat=<4096 caracteres>&op=sign"
    );
}

#[test]
fn an_abridged_url_without_parameters_is_only_the_verb() {
    let url = AfirmaUrl::parse("afirma://websocket").expect("un verbo suelto es valido");

    assert_eq!(url.abridged(), "afirma://websocket");
}

#[test]
fn an_abridged_url_never_shows_the_properties_however_short() {
    let url = AfirmaUrl::parse("afirma://sign?op=sign&properties=dXNlclBhc3N3b3JkPTEyMzQ")
        .expect("la operacion deberia parsearse");

    assert_eq!(
        url.abridged(),
        "afirma://sign?op=sign&properties=<23 caracteres>"
    );
}

#[test]
fn an_abridged_url_never_shows_the_properties_however_short() {
    let url = AfirmaUrl::parse("afirma://sign?properties=dHNhUHdkPXg=").expect("es una URL");

    assert_eq!(url.abridged(), "afirma://sign?properties=<12 caracteres>");
}
