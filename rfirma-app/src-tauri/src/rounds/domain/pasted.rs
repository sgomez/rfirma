//! El enlace de una ronda dentro de lo que la persona pega: suelto, en el mensaje entero, partido en líneas o citado con `>`.

use super::error::{RoundError, Situation};
use super::invitation::is_a_file_id;
use super::key::{RoundKey, RoundLink};

const SCHEME: &str = "rfirma://";
const PLACE: &str = "ronda/";

/// Los caracteres de 128 bits en base64url.
const KEY_LENGTH: usize = 22;

/// Lo más que se mira de un texto pegado, en bytes.
const LARGEST_TEXT: usize = 1024 * 1024;

/// El primer enlace entero que hay en el texto, o si falta o está cortado.
pub fn link_in(text: &str) -> Result<RoundLink, RoundError> {
    if text.len() > LARGEST_TEXT {
        return Err(missing());
    }
    let text = unquoted(text);
    let mut starts = text
        .char_indices()
        .filter(|(_, character)| character.eq_ignore_ascii_case(&'r'))
        .filter_map(|(at, _)| after(SCHEME, &text[at..]))
        .peekable();
    if starts.peek().is_none() {
        return Err(missing());
    }
    starts
        .find_map(link_after_the_scheme)
        .ok_or_else(|| RoundError::new(Situation::LinkCut, "al enlace le falta un trozo"))
}

fn missing() -> RoundError {
    RoundError::new(Situation::LinkMissing, "no hay ningun enlace")
}

/// Las líneas sin las marcas de cita ni los espacios de los lados.
fn unquoted(text: &str) -> String {
    let is_quoting = |character: char| character == '>' || character.is_whitespace();
    text.lines()
        .map(|line| line.trim_start_matches(is_quoting).trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Un enlace partido sigue en la línea siguiente, pero nunca al otro lado de una línea en blanco.
fn across_one_break(text: &str) -> &str {
    text.strip_prefix('\n').unwrap_or(text)
}

/// Lo que sigue a `expected`, que puede estar partido, o nada si el texto no empieza así.
fn after<'a>(expected: &str, text: &'a str) -> Option<&'a str> {
    expected.chars().try_fold(text, |rest, wanted| {
        let mut rest = across_one_break(rest).chars();
        rest.next()?
            .eq_ignore_ascii_case(&wanted)
            .then_some(rest.as_str())
    })
}

fn link_after_the_scheme(text: &str) -> Option<RoundLink> {
    let (invitation, rest) = run(after(PLACE, text)?, usize::MAX);
    let (key, _) = run(after("#", rest)?, KEY_LENGTH);
    Some(RoundLink {
        invitation: Some(invitation).filter(|id| is_a_file_id(id))?,
        key: RoundKey::from_text(&key)?,
    })
}

/// Los caracteres de base64url seguidos, y lo que queda; al llegar a `enough` no pasa de línea.
fn run(text: &str, enough: usize) -> (String, &str) {
    let mut found = String::new();
    let mut rest = text;
    loop {
        let next = if found.len() < enough {
            across_one_break(rest)
        } else {
            rest
        };
        match next.chars().next() {
            Some(character) if character.is_ascii_alphanumeric() || "-_".contains(character) => {
                found.push(character);
                rest = &next[1..];
            }
            _ => return (found, rest),
        }
    }
}

#[cfg(test)]
mod tests;
