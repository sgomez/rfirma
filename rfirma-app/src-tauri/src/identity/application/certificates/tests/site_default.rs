use std::path::Path;

use super::super::{site_default_in, ListedCertificates, SiteDefault};
use super::{StoresWith, CARD, SOFTOKEN};
use crate::identity::adapters::dnie::dnie_store;
use crate::identity::application::readers::{CardListing, LastListing};
use crate::identity::application::tests::a_kit_certificate;
use crate::identity::domain::certificate::{CertificateRef, ListedCertificate, TokenCertificate};
use crate::identity::domain::store::Store;
use crate::identity::ports::{CertificateMemory as _, Relisting as _};
use crate::signing::adapters::memory::Memory;
use crate::signing::application::tests::a_memory;

const INSTALLED: &str = "/home/ada/.local/share/rfirma/certificates";
const LABEL: &str = "APELLIDO NOMBRE - 99999999R";

/// La ventana principal sobre unos almacenes de prueba, con su listado y su memoria en disco.
struct Desktop {
    home: tempfile::TempDir,
    token: StoresWith,
    stores: Vec<Store>,
    listed: ListedCertificates,
    installed_copies: ListedCertificates,
    last: LastListing,
}

impl Desktop {
    fn with(certificates: Vec<TokenCertificate>) -> Self {
        Self {
            home: tempfile::tempdir().expect("deberia haber directorio temporal"),
            stores: vec![Store::module(CARD), a_browser()],
            token: StoresWith::holding(certificates.clone(), certificates),
            listed: ListedCertificates::new(),
            installed_copies: ListedCertificates::new(),
            last: LastListing::default(),
        }
    }

    fn memory(&self) -> Memory {
        a_memory(self.home.path())
    }

    fn over<T>(&self, asked: impl FnOnce(&CardListing<'_>) -> T) -> T {
        let memory = self.memory();
        asked(&CardListing {
            token: &self.token,
            stores: self.stores.clone(),
            installed_dir: Path::new(INSTALLED),
            listed: &self.listed,
            installed_copies: &self.installed_copies,
            memory: &memory,
            last: &self.last,
        })
    }

    fn lists(&self) -> Vec<ListedCertificate> {
        self.over(|listing| listing.relisted().0.unwrap_or_default())
    }

    fn site_default(&self) -> SiteDefault {
        self.over(site_default_in)
    }

    fn puts_by_default(&self, certificate: &TokenCertificate) {
        self.memory()
            .remember_the_site_default(certificate)
            .expect("deberia guardarse");
    }
}

fn a_browser() -> Store {
    Store::nss(SOFTOKEN, Path::new("/home/ada/perfil"))
}

fn signing_certificate_in(store: Store) -> TokenCertificate {
    let der = a_kit_certificate("active-rsa.p12").der().to_vec();
    TokenCertificate::new(CertificateRef::new(store, "token", LABEL, vec![0x01]), der)
}

#[test]
fn with_nothing_saved_there_is_no_site_default() {
    let desktop = Desktop::with(vec![signing_certificate_in(Store::module(CARD))]);

    assert_eq!(desktop.site_default(), SiteDefault::Unset);
}

#[test]
fn the_site_default_of_a_card_or_a_browser_is_the_row_of_the_listing() {
    for store in [Store::module(CARD), a_browser()] {
        let certificate = signing_certificate_in(store);
        let desktop = Desktop::with(vec![certificate.clone()]);
        desktop.puts_by_default(&certificate);
        let rows = desktop.lists();

        let SiteDefault::Found(found) = desktop.site_default() else {
            panic!("deberia encontrarse");
        };

        assert_eq!(*found, rows[0]);
        assert!(found.site_default);
    }
}

#[test]
fn the_site_default_is_found_through_any_copy_of_its_row() {
    let on_the_card = signing_certificate_in(Store::module(CARD));
    let in_the_browser = signing_certificate_in(a_browser());
    let desktop = Desktop::with(vec![on_the_card.clone(), in_the_browser.clone()]);
    let rows = desktop.lists();

    for copy in [on_the_card, in_the_browser] {
        desktop.puts_by_default(&copy);

        let SiteDefault::Found(found) = desktop.site_default() else {
            panic!("deberia encontrarse");
        };
        assert_eq!(found.id, rows[0].id);
    }
}

#[test]
fn the_site_default_is_found_before_anything_is_listed() {
    let certificate = signing_certificate_in(Store::module(CARD));
    let desktop = Desktop::with(vec![certificate.clone()]);
    desktop.puts_by_default(&certificate);

    let SiteDefault::Found(found) = desktop.site_default() else {
        panic!("deberia encontrarse");
    };

    assert_eq!(
        desktop.listed.get(&found.id).as_ref(),
        Some(certificate.reference())
    );
}

#[test]
fn a_site_default_that_is_not_there_is_said_so_and_not_forgotten() {
    let certificate = signing_certificate_in(Store::module(CARD));
    let without_the_card = Desktop::with(Vec::new());
    without_the_card.puts_by_default(&certificate);

    assert_eq!(without_the_card.site_default(), SiteDefault::NotFound);
    assert!(without_the_card
        .memory()
        .site_default_certificate()
        .is_some());
}

#[test]
fn a_site_default_with_no_store_that_opens_is_not_found() {
    let certificate = signing_certificate_in(Store::module(CARD));
    let mut desktop = Desktop::with(Vec::new());
    desktop.stores.clear();
    desktop.puts_by_default(&certificate);

    assert_eq!(desktop.site_default(), SiteDefault::NotFound);
}

#[test]
fn the_dnie_of_another_person_is_not_the_site_default() {
    let on_a_dnie = |file: &str| {
        let reference = CertificateRef::new(dnie_store(), "DNIe", "CertFirmaDigital", None);
        TokenCertificate::new(reference, a_kit_certificate(file).der().to_vec())
    };
    let (hers, someone_elses) = (on_a_dnie("active-rsa.p12"), on_a_dnie("nie-rsa.p12"));
    let mut desktop = Desktop::with(vec![someone_elses]);
    desktop.stores = vec![dnie_store()];
    desktop.puts_by_default(&hers);

    assert_eq!(desktop.site_default(), SiteDefault::NotFound);
    assert!(!desktop.lists()[0].site_default);
}
