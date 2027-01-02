use super::Tsa;

#[test]
fn only_an_http_or_https_url_is_a_tsa() {
    for usable in ["http://tsa.example/sello", "HTTPS://tsa.example:8443"] {
        assert!(Tsa::at(usable, None).is_some(), "{usable}");
    }
    for unusable in [
        "",
        "tsa.example",
        "http://",
        "http://tsa invalida",
        "ftp://tsa.example",
        "socket://tsa.example:318",
        "file:///etc/passwd",
    ] {
        assert!(Tsa::at(unusable, None).is_none(), "{unusable}");
    }
}

#[test]
fn neither_its_name_nor_its_debug_tells_the_credentials() {
    let url = "https://alicia:de-la-url@tsa.example:8443/clave-de-ruta?apikey=de-la-consulta";
    for tsa in [
        Tsa::at(url, None),
        Tsa::at(url, Some(("bernardo", "de-la-sede"))),
    ] {
        let tsa = tsa.expect("la URL vale");

        assert_eq!(tsa.to_string(), "https://tsa.example:8443");
        assert_eq!(format!("{tsa:?}"), "Tsa(https://tsa.example:8443)");
    }
}

#[test]
fn the_declared_login_replaces_the_one_in_the_url() {
    let url = "https://alicia:de-la-url@tsa.example/";

    let declared = Tsa::at(url, Some(("bernardo", "de-la-sede"))).expect("la URL vale");
    let in_the_url = Tsa::at(url, None).expect("la URL vale");

    assert_eq!(declared.login(), Some(("bernardo", "de-la-sede")));
    assert_eq!(declared.url().as_str(), "https://tsa.example/");
    assert_eq!(in_the_url.login(), None);
    assert_eq!(in_the_url.url().as_str(), url);
}
