//! El `mailto:` con el mensaje de la ronda y sin destinatarios; rFirma no manda correos.

use std::fmt::Write as _;

/// La dirección que abre el programa de correo con ese asunto y ese mensaje, sin destinatarios.
pub fn mail_to_nobody(subject: &str, message: &str) -> String {
    let message = message.replace("\r\n", "\n").replace('\n', "\r\n");
    format!(
        "mailto:?subject={}&body={}",
        percent_encoded(subject),
        percent_encoded(&message)
    )
}

/// Un `+` por espacio, como en un formulario, llegaría tal cual al correo (RFC 6068).
fn percent_encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
        encoded
    })
}

#[cfg(test)]
mod tests;
