use std::path::{Path, PathBuf};

use super::*;
use crate::documents::domain::mass_signing::{DocumentOutcome, Inspection, MassEntry};

const A_PORTAL_DESTINATION: &str = "/run/user/1000/doc/5a1c02f7/Firmados";

fn a_list_with(input: &str) -> Listed {
    Listed {
        entries: vec![MassEntry {
            id: "asa".to_owned(),
            input: PathBuf::from(input),
            inside: Some(("Contratos".to_owned(), PathBuf::from("2024/x.pdf"))),
            inspection: Inspection::Admitted {
                previous_signatures: true,
                page_count: Some(2),
            },
            included: true,
        }],
        ..Listed::default()
    }
}

#[test]
fn a_document_signed_into_the_destination_shows_its_folder_from_the_destination_and_no_path() {
    let input = "/run/user/1000/doc/1e8b83b9/Contratos/2024/x.pdf";
    let outcome = DocumentOutcome {
        input: PathBuf::from(input),
        result: Ok(PathBuf::from_iter([
            A_PORTAL_DESTINATION,
            "Contratos",
            "2024",
            "x-firmado.pdf",
        ])),
        warnings: Vec::new(),
    };

    let view = MassSigningOutcomeView::of(
        &outcome,
        &a_list_with(input),
        Path::new(A_PORTAL_DESTINATION),
    );

    assert_eq!(view.id, "asa");
    assert_eq!(view.signed_name.as_deref(), Some("x-firmado.pdf"));
    assert_eq!(
        view.signed_folder,
        Some(
            PathBuf::from_iter(["Firmados", "Contratos", "2024"])
                .display()
                .to_string()
        )
    );
}

#[test]
fn a_row_tells_the_pages_that_do_not_resolve_in_its_document() {
    let listed = a_list_with("/home/quien/Contratos/2024/x.pdf");
    let last_three = PageSet::written("-3--1").expect("se lee");

    let view = MassSigningListView::of(
        &listed,
        Some(&last_three),
        MassSigningDestinationView {
            folder: "Firmados".to_owned(),
            refusal: None,
            beside_the_originals: 0,
            folder_entered: true,
        },
    );

    assert!(view.documents[0].pages_unresolved);
    assert_eq!(
        view.documents[0].folder,
        Some(Path::new("Contratos").join("2024").display().to_string())
    );
    assert_eq!(view.with_previous_signatures, 1);
}

#[test]
fn a_row_tells_how_many_pages_its_document_has() {
    let view = MassSigningListView::of(
        &a_list_with("/home/quien/Contratos/2024/x.pdf"),
        None,
        MassSigningDestinationView {
            folder: "Firmados".to_owned(),
            refusal: None,
            beside_the_originals: 0,
            folder_entered: true,
        },
    );

    assert_eq!(view.documents[0].pages, Some(2));
}

#[test]
fn a_row_tells_whether_it_is_marked() {
    let mut listed = a_list_with("/home/quien/Contratos/2024/x.pdf");
    listed.entries[0].included = false;

    let view = MassSigningListView::of(
        &listed,
        None,
        MassSigningDestinationView {
            folder: "Firmados".to_owned(),
            refusal: None,
            beside_the_originals: 0,
            folder_entered: true,
        },
    );

    assert!(!view.documents[0].included);
}

#[test]
fn the_destination_tells_whether_a_folder_entered_and_loose_files_do_not() {
    let a_folder = a_list_with("/home/quien/Contratos/2024/x.pdf");
    let mut loose = a_folder.clone();
    loose.entries[0].inside = None;

    let of_a_folder = MassSigningDestinationView::of("Firmados", None, 0, &a_folder);
    let of_loose_files = MassSigningDestinationView::of("Firmados", None, 0, &loose);

    assert!(of_a_folder.folder_entered);
    assert!(!of_loose_files.folder_entered);
}
