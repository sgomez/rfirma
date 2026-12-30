//! Qué nombra a una versión del documento: su SHA-256 en hexadecimal.

/// El SHA-256 del contenido, en hexadecimal.
pub fn sha256_of(content: &[u8]) -> String {
    openssl::sha::sha256(content)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Si el texto es un SHA-256 como los escribe `sha256_of`.
pub fn is_a_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
