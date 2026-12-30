use super::*;

fn proposed(holder: &str, names: &[&str]) -> Option<usize> {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let everybody: Vec<usize> = (0..names.len()).collect();
    probably(holder, &names, &everybody)
}

#[test]
fn the_only_name_wholly_inside_the_holder_is_proposed() {
    let holder = "PEÑA GARCÍA LUIS ÁNGEL - 00000000T";
    for name in [
        "Luis Peña",
        "luis pena",
        "LUIS PEN\u{303}A",
        "Peña García, Luis Ángel",
        "Angel  Peña",
        "Luis Peña García",
    ] {
        assert_eq!(proposed(holder, &["Ana Ruiz", name]), Some(1), "{name}");
    }
}

#[test]
fn a_name_that_does_not_fit_whole_is_not_proposed() {
    let holder = "PEÑA GARCIA LUIS - 00000000T";
    for name in [
        "Luis Peñas",
        "Luis Peña Soto",
        "Lui Peña",
        "Luis Peña García García",
        "·",
        "",
    ] {
        assert_eq!(proposed(holder, &["Ana Ruiz", name]), None, "{name}");
    }
}

#[test]
fn several_that_fit_are_not_guessed() {
    let holder = "RUIZ SOTO ANA";

    assert_eq!(proposed(holder, &["Ana Ruiz", "Ana Ruiz"]), None);
    assert_eq!(proposed(holder, &["Ana Ruiz", "Ana Soto"]), None);
}

#[test]
fn whoever_has_already_signed_is_not_proposed() {
    let names = ["Ana Ruiz".to_owned(), "Ana Ruiz".to_owned()];

    assert_eq!(probably("RUIZ SOTO ANA", &names, &[1]), Some(1));
    assert_eq!(probably("RUIZ SOTO ANA", &names, &[]), None);
}
