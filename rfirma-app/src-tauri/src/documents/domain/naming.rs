//! Reglas de nomenclatura para el documento firmado y resolución de homónimos (ADR-0011).

/// Sufijo añadido al nombre del documento original.
pub const SIGNED_SUFFIX: &str = "-firmado";

/// Primer número para desempate de homónimos.
pub const FIRST_NUMBER: u32 = 2;

/// Límite máximo de comprobaciones de homónimos antes de desistir.
pub const MAX_NAMESAKES: u32 = 999;

const FALLBACK_STEM: &str = "documento";

/// En bytes: con el sufijo, el número y lo que añade el temporal, cabe en los 255 de un nombre de fichero.
const LONGEST_STEM: usize = 180;

/// Genera el nombre canónico del documento firmado a partir del nombre original.
pub fn signed_name(original: &str) -> String {
    let (stem, extension) = split_extension(original);
    let stem = if stem.is_empty() { FALLBACK_STEM } else { stem };
    let unnumbered = without_the_number(stem);
    if ends_with_the_suffix(unnumbered) {
        return format!("{unnumbered}{extension}");
    }
    format!("{stem}{SIGNED_SUFFIX}{extension}")
}

/// El nombre propuesto por un desconocido, como nombre de un PDF: sin carpetas ni caracteres que un disco no admita o que engañen a la vista.
pub fn safe_name(proposed: &str) -> String {
    let last = proposed.rsplit(['/', '\\']).next().unwrap_or_default();
    let shown: String = last
        .chars()
        .filter(|character| !character.is_control() && !is_invisible(*character))
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            _ => character,
        })
        .collect();
    let stem = trimmed(without_pdf(trimmed(&shown)));
    let stem = trimmed(cut(stem));
    let stem = if stem.is_empty() { FALLBACK_STEM } else { stem };
    format!("{stem}.pdf")
}

/// Añade el número de desempate al nombre: `contrato-firmado-2.pdf`.
pub fn numbered(name: &str, number: u32) -> String {
    let (stem, extension) = split_extension(name);
    format!("{stem}-{number}{extension}")
}

fn trimmed(name: &str) -> &str {
    name.trim_matches(|character: char| character == '.' || character.is_whitespace())
}

fn cut(stem: &str) -> &str {
    let ends = stem.char_indices().map(|(at, first)| at + first.len_utf8());
    let end = ends.take_while(|end| *end <= LONGEST_STEM).last();
    &stem[..end.unwrap_or_default()]
}

fn without_pdf(name: &str) -> &str {
    match split_extension(name) {
        (stem, extension) if extension.eq_ignore_ascii_case(".pdf") => stem,
        _ => name,
    }
}

/// Los caracteres que no se ven o que cambian el orden en que se lee el nombre.
fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
    )
}

fn ends_with_the_suffix(stem: &str) -> bool {
    let (stem, suffix) = (stem.as_bytes(), SIGNED_SUFFIX.as_bytes());
    stem.len() >= suffix.len() && stem[stem.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn without_the_number(stem: &str) -> &str {
    match stem.rsplit_once('-') {
        Some((head, number))
            if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            head
        }
        _ => stem,
    }
}

fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

#[cfg(test)]
mod tests;
