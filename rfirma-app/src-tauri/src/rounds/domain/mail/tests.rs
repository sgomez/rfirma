use super::*;

#[test]
fn the_mail_has_no_recipient_and_keeps_the_link_on_its_own_line() {
    let url = mail_to_nobody(
        "Firmar «Contrato & anexo»",
        "Ábrelo en rFirma:\nrfirma://ronda/abc#d-_e\n¿Dudas? 100 %",
    );

    assert_eq!(
        url,
        "mailto:?subject=Firmar%20%C2%ABContrato%20%26%20anexo%C2%BB\
         &body=%C3%81brelo%20en%20rFirma%3A%0D%0Arfirma%3A%2F%2Fronda%2Fabc%23d-_e%0D%0A\
         %C2%BFDudas%3F%20100%20%25"
    );
}

#[test]
fn a_message_with_windows_line_breaks_does_not_double_them() {
    assert_eq!(
        mail_to_nobody("a", "b\r\nc"),
        "mailto:?subject=a&body=b%0D%0Ac"
    );
}
