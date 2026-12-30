use super::*;
use crate::rounds::domain::error::Situation;

const ID: &str = "1aB_cD-eF0123456789abcdefghijklmno";
const KEY: &str = "AAECAwQFBgcICQoLDA0ODw";

fn link() -> String {
    format!("rfirma://ronda/{ID}#{KEY}")
}

fn found_in(text: &str) -> Result<String, Situation> {
    link_in(text)
        .map(|link| link.to_string())
        .map_err(|error| error.situation())
}

#[test]
fn the_link_is_found_wherever_it_is_pasted() {
    let link = link();
    let (start, end) = link.split_at(31);
    let (scheme, rest) = link.split_at(10);
    let (up_to_the_key, half_a_key) = link.split_at(link.len() - 9);
    let texts = [
        link.clone(),
        format!("  {link}\n"),
        format!("Tenemos que firmar «Contrato».\n\n{link}\n\nNo lo reenvíes: quien lo tenga puede leerlo."),
        format!("Tenemos que firmar.\r\n\r\n{link}\r\nNo lo reenvíes."),
        format!("Pega esto ({link}), por favor"),
        format!("<{link}>"),
        format!("{start}\n{end}"),
        format!("{start}\r\n{end}\r\nNo lo reenvíes"),
        format!("{start}  \n   {end} y nada más"),
        format!("{scheme}\n{rest}"),
        format!("{up_to_the_key}\n{half_a_key}\nNo"),
        format!("> Tenemos que firmar.\n>\n> {link}\n>\n> No lo reenvíes"),
        format!(">> {start}\n>> {end}\n>> No lo reenvíes"),
        format!("> > {start}\n> > {end}"),
        format!("rfirma://ronda/roto\n\n{link}"),
        link.replace("rfirma", "RFirma"),
    ];

    for text in texts {
        assert_eq!(found_in(&text), Ok(link.clone()), "{text}");
    }
}

#[test]
fn a_text_without_a_link_says_there_is_none() {
    for text in [
        "",
        "Mira el contrato en https://rfirma.com",
        "https://drive.google.com/file/d/1aB_cD-eF0123456789abcdefghijklmno",
        "afirma://sign?id=1",
    ] {
        assert_eq!(found_in(text), Err(Situation::LinkMissing), "{text}");
    }
}

#[test]
fn a_link_that_lost_a_piece_says_so_and_never_takes_the_text_that_follows() {
    let link = link();
    let without = |chars: usize| &link[..link.len() - chars];
    let texts = [
        "rfirma://".to_owned(),
        "rfirma://ron".to_owned(),
        "rfirma://ronda/".to_owned(),
        format!("rfirma://ronda/{ID}"),
        format!("rfirma://ronda/{ID}#"),
        without(1).to_owned(),
        format!("{}\n\nabcdefghijklmnopqrstuvwxyz", without(5)),
        format!("{}\nNo lo reenvíes", without(2)),
        format!("{} abcdefghijklmnopqrstuvwxyz", without(5)),
        format!("rfirma://ronda/{ID}{KEY}"),
    ];

    for text in texts {
        assert_eq!(found_in(&text), Err(Situation::LinkCut), "{text}");
    }
}

#[test]
fn only_the_alphabet_and_the_length_of_an_identifier_and_a_key_are_admitted() {
    for (id, key) in [
        ("../../etc/passwd/aaaaaaaaaaaa", KEY),
        ("evil.example/aaaaaaaaaaaaaaaaaaaaa", KEY),
        ("1aB?export=x&id=aaaaaaaaaaaaaaaaaa", KEY),
        ("corto", KEY),
        (&"a".repeat(101), KEY),
        ("áéíóúáéíóúáéíóúáéíóúáéíóú", KEY),
        (ID, "AAECAwQFBgcICQoLDA0ODwAA"),
        (ID, "AAECAwQFBgcICQoLDA0O+/"),
        (ID, "AAECAwQFBgcICQoLDA0ODx"),
    ] {
        let text = format!("rfirma://ronda/{id}#{key}");
        assert_eq!(found_in(&text), Err(Situation::LinkCut), "{text}");
    }
}

#[test]
fn a_huge_text_is_not_searched() {
    let text = format!("{}{}", "a ".repeat(1024 * 1024), link());

    assert_eq!(found_in(&text), Err(Situation::LinkMissing));
}
