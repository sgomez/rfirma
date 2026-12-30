use super::*;

const TEXT: &str = "AAECAwQFBgcICQoLDA0ODw";

/// Calculada fuera de rFirma: HMAC-SHA-256 de los 16 bytes con la clave «rfirma-ronda-v1», en bech32.
const IDENTITY: &str =
    "AGE-SECRET-KEY-PQ-1N3RGEZR8V68AKNKNT84FJPS9C8MDP2WAH0PTMJ08RSMSM0S2N9DSXGHG2L";

#[test]
fn the_identity_is_the_one_every_rfirma_derives_from_the_same_link() {
    use age::secrecy::ExposeSecret as _;

    let key = RoundKey::from_text(TEXT).expect("son 128 bits");
    let identity = key.identity().expect("sale una identidad");

    assert_eq!(identity.to_string().expose_secret(), IDENTITY);
}

#[test]
fn the_link_carries_the_invitation_and_the_key() {
    let link = RoundLink {
        invitation: "1AbC".to_owned(),
        key: RoundKey::from_text(TEXT).expect("son 128 bits"),
    };

    assert_eq!(link.to_string(), format!("rfirma://ronda/1AbC#{TEXT}"));
    assert!(!format!("{link:?}").contains(TEXT));
}

#[test]
fn only_128_bits_in_base64url_are_a_key() {
    for not_a_key in [
        "",
        "AAECAwQFBgcICQoLDA0O",
        "AAECAwQFBgcICQoLDA0OD+",
        "AAECAwQFBgcICQoLDA0ODxA",
    ] {
        assert_eq!(RoundKey::from_text(not_a_key), None, "«{not_a_key}»");
    }
}
