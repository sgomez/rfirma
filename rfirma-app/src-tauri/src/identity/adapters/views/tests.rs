use super::{
    CapacityView, CertificateView, ReaderNewsView, SecretView, SiteDefaultView, StatusView,
    StoreMarkView,
};
use crate::identity::application::certificates::SiteDefault;
use crate::identity::application::readers::ReaderNews;
use crate::identity::domain::browsers::{browser_named, BrowserChannel, NssOwner};
use crate::identity::domain::certificate::{Capacity, CertificateStatus, ListedCertificate};
use crate::identity::domain::readers::{ReaderStatus, ReadyCard};
use crate::identity::domain::secret::StoreSecret;
use crate::identity::domain::store::StoreClass;

fn a_browser_store(name: &str, channel: BrowserChannel) -> StoreClass {
    StoreClass::Browser(NssOwner::Browser {
        browser: browser_named(name).expect("el navegador esta en la tabla"),
        channel,
    })
}

#[test]
fn the_secret_crosses_as_one_of_three_kinds_and_never_as_a_string() {
    assert_eq!(
        serde_json::to_string(&SecretView::from(StoreSecret::NotNeeded)).expect("serializa"),
        r#"{"kind":"notNeeded"}"#
    );
    assert_eq!(
        serde_json::to_string(&SecretView::from(StoreSecret::TypedOnScreen)).expect("serializa"),
        r#"{"kind":"typedOnScreen"}"#
    );
    assert_eq!(
        serde_json::to_string(&SecretView::from(StoreSecret::TypedOnTheReaderKeypad))
            .expect("serializa"),
        r#"{"kind":"typedOnTheReaderKeypad"}"#
    );
}

#[test]
fn a_certificate_crosses_without_its_der_and_without_its_module() {
    let view = a_view();
    let json = serde_json::to_string(&view).expect("serializa");

    assert!(json.contains(r#""holderName":"LOVELACE BYRON ADA""#));
    assert!(json.contains(r#""givenName":"ADA""#));
    assert!(json.contains(r#""surname":"LOVELACE BYRON""#));
    assert!(!json.contains(r#""der""#), "el DER no sale: {json}");
    assert!(!json.contains('/'), "no sale ninguna ruta: {json}");
}

#[test]
fn a_representative_certificate_crosses_with_its_entity_name() {
    let mut row = a_row_in(vec![StoreClass::Installed], false);
    row.capacity = Capacity::Representative {
        entity: "ENTIDAD DE PRUEBAS".to_owned(),
    };

    let json = serde_json::to_string(&CertificateView::from(row)).expect("serializa");

    assert!(json.contains(r#""capacity":"representative""#), "{json}");
    assert!(
        json.contains(r#""entityName":"ENTIDAD DE PRUEBAS""#),
        "{json}"
    );
}

#[test]
fn a_certificate_that_represents_no_entity_crosses_without_an_entity_name() {
    for (capacity, name) in [
        (Capacity::Personal, "personal"),
        (Capacity::EntitySeal, "entitySeal"),
    ] {
        let mut row = a_row_in(vec![StoreClass::Installed], false);
        row.capacity = capacity;

        let json = serde_json::to_string(&CertificateView::from(row)).expect("serializa");

        assert!(json.contains(&format!(r#""capacity":"{name}""#)), "{json}");
        assert!(json.contains(r#""entityName":null"#), "{json}");
    }
}

fn a_view() -> CertificateView {
    CertificateView {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        label: "ETIQUETA".to_owned(),
        holder_name: "LOVELACE BYRON ADA".to_owned(),
        stamped_signer: "LOVELACE BYRON ADA".to_owned(),
        given_name: "ADA".to_owned(),
        surname: "LOVELACE BYRON".to_owned(),
        id_number: "IDCES-00000000T".to_owned(),
        organization_identifier: None,
        entity_name: None,
        capacity: CapacityView::Personal,
        issuer: "FNMT-RCM".to_owned(),
        certificate_serial_number: "1234567890".to_owned(),
        stores: vec![StoreMarkView::Installed],
        status: StatusView::Valid {
            not_after: 1_900_000_000,
        },
        remembered: false,
        site_default: false,
        stuck: false,
        installed: false,
    }
}

fn a_row_in(stores: Vec<StoreClass>, from_a_dnie: bool) -> ListedCertificate {
    ListedCertificate {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        label: "ETIQUETA".to_owned(),
        holder_name: String::new(),
        stamped_signer: String::new(),
        given_name: String::new(),
        surname: String::new(),
        id_number: String::new(),
        organization_identifier: None,
        capacity: Capacity::Personal,
        issuer: String::new(),
        certificate_serial_number: String::new(),
        store: stores[0],
        stores,
        from_a_dnie,
        status: CertificateStatus::Valid { not_after: 0 },
        remembered: false,
        site_default: false,
        stuck: false,
        installed: false,
    }
}

#[test]
fn a_row_crosses_every_store_it_is_in_but_not_the_one_behind_its_handle() {
    let view = CertificateView::from(a_row_in(
        vec![
            StoreClass::Card,
            a_browser_store("Firefox", BrowserChannel::Native),
        ],
        false,
    ));
    let json = serde_json::to_string(&view).expect("serializa");

    assert!(!json.contains(r#""store":"#), "{json}");
    assert!(
        json.contains(r#""stores":["card",{"browser":{"name":"Firefox","channel":null}}]"#),
        "{json}"
    );
}

#[test]
fn a_dnie_row_carries_the_dnie_chip_in_place_of_the_card_one() {
    let view = CertificateView::from(a_row_in(vec![StoreClass::Card], true));

    assert_eq!(view.stores, [StoreMarkView::Dnie]);
}

#[test]
fn a_dnie_certificate_copied_into_another_store_keeps_that_store_label() {
    let view = CertificateView::from(a_row_in(
        vec![a_browser_store("Firefox", BrowserChannel::Native)],
        true,
    ));

    assert_eq!(
        view.stores,
        [StoreMarkView::Browser {
            name: "Firefox".to_owned(),
            channel: None
        }]
    );
}

#[test]
fn the_classes_that_are_not_a_browser_cross_with_the_marks_they_always_had() {
    let view = a_view_with(vec![
        StoreClass::Card,
        StoreClass::Nssdb,
        StoreClass::Installed,
        StoreClass::Windows,
    ]);

    assert_eq!(
        serde_json::to_string(&view.stores).expect("serializa"),
        r#"["card","nssdb","installed","windows"]"#
    );
}

#[test]
fn a_browser_store_crosses_with_its_proper_name_and_its_optional_channel() {
    let view = a_view_with(vec![
        a_browser_store("Brave", BrowserChannel::Flatpak),
        a_browser_store("Firefox", BrowserChannel::Snap),
        a_browser_store("Brave", BrowserChannel::Native),
    ]);

    assert_eq!(
        serde_json::to_string(&view.stores).expect("serializa"),
        concat!(
            r#"[{"browser":{"name":"Brave","channel":"Flatpak"}},"#,
            r#"{"browser":{"name":"Firefox","channel":"Snap"}},"#,
            r#"{"browser":{"name":"Brave","channel":null}}]"#
        )
    );
}

#[test]
fn the_chromium_store_shared_by_the_native_browsers_crosses_as_its_own_mark() {
    let view = a_view_with(vec![StoreClass::Browser(NssOwner::SharedChromium)]);

    assert_eq!(
        serde_json::to_string(&view.stores).expect("serializa"),
        r#"["sharedChromium"]"#
    );
}

fn a_view_with(stores: Vec<StoreClass>) -> CertificateView {
    CertificateView::from(a_row_in(stores, false))
}

#[test]
fn the_status_crosses_with_its_payload() {
    let not_yet = StatusView::from(CertificateStatus::NotYetValid { not_before: 42 });
    let unreadable = StatusView::from(CertificateStatus::Unreadable {
        detail: "PEM error".to_owned(),
    });

    assert_eq!(
        serde_json::to_string(&not_yet).expect("serializa"),
        r#"{"kind":"notYetValid","notBefore":42}"#
    );
    assert_eq!(
        serde_json::to_string(&unreadable).expect("serializa"),
        r#"{"kind":"unreadable","detail":"PEM error"}"#
    );
}

fn news(reader: ReaderStatus, certificates: Option<Vec<ListedCertificate>>) -> String {
    serde_json::to_string(&ReaderNewsView::from(ReaderNews {
        reader,
        certificates,
    }))
    .expect("serializa")
}

#[test]
fn the_reader_news_crosses_with_its_status_as_a_kind_and_the_list_only_when_it_changed() {
    assert_eq!(
        news(ReaderStatus::Reading, None),
        r#"{"reader":{"kind":"reading"},"certificates":null}"#
    );
    assert_eq!(
        news(ReaderStatus::Ready(ReadyCard::Dnie), Some(Vec::new())),
        r#"{"reader":{"kind":"dnieReady"},"certificates":[]}"#
    );
    for (status, kind) in [
        (ReaderStatus::NoReader, "noReader"),
        (ReaderStatus::Unavailable, "unavailable"),
        (ReaderStatus::NoCard, "noCard"),
        (ReaderStatus::Ready(ReadyCard::Other), "cardReady"),
        (ReaderStatus::Unreadable, "unreadable"),
        (ReaderStatus::LegacyDnie, "legacyDnie"),
        (ReaderStatus::BurnedDnie, "burnedDnie"),
    ] {
        assert!(
            news(status, None).contains(&format!(r#"{{"kind":"{kind}"}}"#)),
            "{status:?}"
        );
    }
}

#[test]
fn the_three_cases_of_the_site_default_cross_apart() {
    let crossed = |site_default: SiteDefault| {
        serde_json::to_value(SiteDefaultView::from(site_default)).expect("serializa")
    };

    assert_eq!(crossed(SiteDefault::Unset)["kind"], "unset");
    assert_eq!(crossed(SiteDefault::NotFound)["kind"], "notFound");

    let row = a_row_in(vec![StoreClass::Card], false);
    let id = row.id.clone();
    let found = crossed(SiteDefault::Found(Box::new(row)));
    assert_eq!(found["kind"], "found");
    assert_eq!(found["certificate"]["id"], id.as_str());
}
