use super::{
    attribute, capacity_of, common_name_of, given_name_and_surname, holder_of, is_entity_seal,
    is_pseudonym, is_representative, organization_identifier_of, without_semantics_prefix,
};
use crate::identity::domain::certificate::Capacity;

#[test]
fn reads_the_holder_and_the_id_out_of_the_subject() {
    let (name, id) = holder_of(Some(
        "CN=LOVELACE BYRON ADA, SERIALNUMBER=IDCES-00000000T, O=FNMT-RCM",
    ));

    assert_eq!(name, "LOVELACE BYRON ADA");
    assert_eq!(id, "IDCES-00000000T");
}

#[test]
fn a_subject_without_the_fields_gives_empty_strings_and_not_a_panic() {
    assert_eq!(holder_of(None), (String::new(), String::new()));
}

#[test]
fn a_subject_with_the_pseudonym_rdn_is_a_pseudonym_certificate() {
    for subject in [
        "CN=SEUDONIMO, 2.5.4.65=ADA, C=ES",
        "CN=SEUDONIMO, OID.2.5.4.65=ADA, C=ES",
        "CN=SEUDONIMO, pseudonym=ADA, C=ES",
    ] {
        assert!(is_pseudonym(Some(subject)), "«{subject}» es de seudónimo");
    }
}

#[test]
fn a_subject_without_that_rdn_is_not_a_pseudonym_certificate() {
    assert!(!is_pseudonym(Some(
        "CN=LOVELACE BYRON ADA - 99999999R, serialNumber=IDCES-99999999R, C=ES"
    )));
    assert!(!is_pseudonym(None));
}

#[test]
fn the_issuer_is_the_authority_and_not_the_organisation_of_the_holder() {
    let subject = "CN=EIDAS CERTIFICADO PRUEBAS - 99999999R, serialNumber=IDCES-99999999R, C=ES";
    let issuer = "CN=AC FNMT Usuarios, OU=Ceres, O=FNMT-RCM, C=ES";

    assert_eq!(common_name_of(Some(issuer)), "AC FNMT Usuarios");
    assert_eq!(attribute("O=", subject), "");
}

#[test]
fn the_organisation_of_a_public_employee_is_never_read_as_the_issuer() {
    let subject = "CN=LOVELACE BYRON ADA, O=AYUNTAMIENTO DE CADIZ, C=ES";
    let issuer = "CN=AC Administracion Publica, O=FNMT-RCM, C=ES";

    let (name, id) = holder_of(Some(subject));

    assert_eq!(name, "LOVELACE BYRON ADA");
    assert_eq!(id, "");
    assert_eq!(common_name_of(Some(issuer)), "AC Administracion Publica");
}

#[test]
fn the_holder_of_a_company_representative_is_read_whole() {
    let subject = "CN=LOVELACE BYRON ADA - R: B00000000, SERIALNUMBER=IDCES-00000000T, \
                    O=ANALYTICAL ENGINES SL, C=ES";

    let (name, id) = holder_of(Some(subject));

    assert_eq!(name, "LOVELACE BYRON ADA - R: B00000000");
    assert_eq!(id, "IDCES-00000000T");
}

#[test]
fn a_common_name_with_an_escaped_comma_is_read_whole() {
    let subject = "CN=APELLIDO1 APELLIDO2\\, NOMBRE (FIRMA), SERIALNUMBER=00000000T, C=ES";

    let (name, id) = holder_of(Some(subject));

    assert_eq!(name, "APELLIDO1 APELLIDO2, NOMBRE (FIRMA)");
    assert_eq!(id, "00000000T");
}

#[test]
fn a_literal_backslash_before_the_comma_does_not_escape_it() {
    let subject = "CN=FOO\\\\,SERIALNUMBER=00000000T";

    let (name, id) = holder_of(Some(subject));

    assert_eq!(name, "FOO\\");
    assert_eq!(id, "00000000T");
}

#[test]
fn an_issuer_without_a_common_name_falls_back_instead_of_going_blank() {
    assert_eq!(common_name_of(Some("O=FNMT-RCM, C=ES")), "FNMT-RCM");
    assert_eq!(common_name_of(Some("OU=Ceres, C=ES")), "OU=Ceres, C=ES");
    assert_eq!(common_name_of(None), "");
}

#[test]
fn given_name_and_surname_come_from_their_own_rdns_not_the_common_name() {
    let subject = "CN=LOVELACE BYRON ADA, GN=ADA, SN=LOVELACE BYRON, SERIALNUMBER=IDCES-00000000T";

    let (given, surname) = given_name_and_surname(Some(subject));

    assert_eq!(given, "ADA");
    assert_eq!(surname, "LOVELACE BYRON");
}

#[test]
fn given_name_and_surname_are_empty_when_the_certificate_does_not_carry_them() {
    let subject = "CN=LOVELACE BYRON ADA - R: B00000000, SERIALNUMBER=IDCES-00000000T";

    assert_eq!(
        given_name_and_surname(Some(subject)),
        (String::new(), String::new())
    );
    assert_eq!(given_name_and_surname(None), (String::new(), String::new()));
}

#[test]
fn organization_identifier_reads_any_of_the_three_forms_of_the_rdn() {
    for subject in [
        "CN=REPRESENTANTE, 2.5.4.97=VATES-A00000000, C=ES",
        "CN=REPRESENTANTE, OID.2.5.4.97=VATES-A00000000, C=ES",
        "CN=REPRESENTANTE, organizationIdentifier=VATES-A00000000, C=ES",
    ] {
        assert_eq!(
            organization_identifier_of(Some(subject)),
            Some("VATES-A00000000".to_owned())
        );
    }
}

#[test]
fn organization_identifier_is_nothing_when_the_certificate_does_not_carry_it() {
    assert_eq!(
        organization_identifier_of(Some("CN=LOVELACE BYRON ADA, C=ES")),
        None
    );
    assert_eq!(organization_identifier_of(None), None);
}

#[test]
fn is_representative_when_the_organisation_and_a_natural_person_holder_are_both_there() {
    assert!(is_representative(Some("VATES-A00000000"), "NOMBRE", ""));
    assert!(is_representative(Some("VATES-A00000000"), "", "APELLIDO"));
}

#[test]
fn is_not_representative_without_an_organisation_identifier() {
    assert!(!is_representative(None, "NOMBRE", "APELLIDO"));
}

#[test]
fn an_entity_certificate_without_a_natural_person_holder_is_not_representative() {
    assert!(!is_representative(Some("VATES-A00000000"), "", ""));
}

#[test]
fn is_an_entity_seal_with_an_organisation_and_a_serial_number_but_no_natural_person() {
    assert!(is_entity_seal(
        Some("VATES-Q0000000J"),
        "",
        "",
        "VATES-Q0000000J"
    ));
}

#[test]
fn is_not_an_entity_seal_with_a_natural_person_holder_or_without_a_serial_number() {
    assert!(!is_entity_seal(
        Some("VATES-Q0000000J"),
        "NOMBRE",
        "",
        "IDCES-00000000T"
    ));
    assert!(!is_entity_seal(Some("VATES-Q0000000J"), "", "", ""));
    assert!(!is_entity_seal(None, "", "", "IDCES-00000000T"));
}

#[test]
fn a_der_that_does_not_parse_gives_no_holder_to_prompt_with() {
    assert_eq!(
        super::prompted_holder_of(b"esto no es un certificado"),
        None
    );
    assert_eq!(super::prompted_holder_of(&[]), None);
}

#[test]
fn the_identifier_loses_its_semantics_prefix_and_nothing_else() {
    assert_eq!(without_semantics_prefix("IDCES-00000000T"), "00000000T");
    assert_eq!(without_semantics_prefix("VATES-B00000000"), "B00000000");
    assert_eq!(without_semantics_prefix("00000000T"), "00000000T");
    assert_eq!(without_semantics_prefix("ab-cdefg"), "ab-cdefg");
}

#[test]
fn each_certificate_of_the_kit_signs_in_its_own_capacity() {
    for (file, capacity) in [
        ("seal-ecc.p12", Capacity::EntitySeal),
        (
            "representative-legal-entity-rsa.p12",
            Capacity::Representative {
                entity: "ENTIDAD DE PRUEBAS".to_owned(),
            },
        ),
        ("nie-ecc.p12", Capacity::Personal),
        ("active-rsa.p12", Capacity::Personal),
        ("pseudonym-rsa.p12", Capacity::Personal),
    ] {
        let certificate = crate::identity::application::tests::a_kit_certificate(file);
        assert_eq!(capacity_of(&certificate), capacity, "{file}");
    }
}
