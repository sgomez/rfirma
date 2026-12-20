//! Los certificados que se emitirán en 2027 —un NIE de cada rama y un sello de entidad ECC— en el token `rfirma-test-2027` (ADR-0014).

#[path = "pkcs11_token/support.rs"]
#[allow(dead_code, unused_imports)]
mod support;

use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::identity::application::certificates::{rows_of, ListedCertificates};
use rfirma_lib::identity::domain::certificate::ListedCertificate;
use rfirma_lib::identity::domain::holder::prompted_holder_of;
use rfirma_lib::signing::adapters::memory::Memory;

use support::{certificate_labelled, certificates};

const NIE_ECC: &str = "FNMT-NIE-ECC-X0000000T";
const NIE_RSA: &str = "FNMT-NIE-RSA-X0000000T";
const SEAL_ECC: &str = "FNMT-SELLO-ECC-Q0000000J";

const NIE_HOLDER: &str = "APELLIDOUNOÑ APELLIDODOS NOMBRE - X0000000T";

fn row_of(label: &str) -> ListedCertificate {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    rows_of(
        certificates(),
        &home.path().join("certificates"),
        &ListedCertificates::new(),
        &ListedCertificates::new(),
        &Memory::at(&Paths::under(home.path())),
    )
    .into_iter()
    .find(|row| row.label == label)
    .unwrap_or_else(|| panic!("el listado no trae {label}: just certs install"))
}

#[test]
fn a_nie_is_listed_with_its_holder_and_its_accented_letter_intact() {
    for label in [NIE_ECC, NIE_RSA] {
        let row = row_of(label);

        assert_eq!(row.holder_name, NIE_HOLDER, "{label}");
        assert_eq!(row.given_name, "NOMBRE", "{label}");
        assert_eq!(row.surname, "APELLIDOUNOÑ APELLIDODOS", "{label}");
        assert_eq!(row.id_number, "IDCES-X0000000T", "{label}");
        assert_eq!(row.entity_name, None, "{label}");
    }
}

#[test]
fn the_secret_dialog_names_a_nie_by_its_number_without_the_prefix() {
    for label in [NIE_ECC, NIE_RSA] {
        let holder = prompted_holder_of(certificate_labelled(label).der())
            .unwrap_or_else(|| panic!("{label} tenia que dar un titular"));

        assert_eq!(holder.name, NIE_HOLDER, "{label}");
        assert_eq!(holder.id_number, "X0000000T", "{label}");
    }
}

#[test]
fn an_entity_seal_is_neither_a_representative_nor_a_natural_person() {
    let row = row_of(SEAL_ECC);

    assert_eq!(row.holder_name, "SERVICIO DE PRUEBAS");
    assert_eq!(row.stamped_signer, "SERVICIO DE PRUEBAS");
    assert_eq!(
        row.organization_identifier.as_deref(),
        Some("VATES-Q0000000J")
    );
    assert_eq!(row.entity_name, None);
    assert_eq!(
        row.capacity,
        rfirma_lib::identity::domain::holder::Capacity::EntitySeal
    );
    assert_eq!((row.given_name.as_str(), row.surname.as_str()), ("", ""));
}
