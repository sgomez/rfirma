use std::path::{Path, PathBuf};

use super::*;

const DESTINATION: &str = "/home/quien/Firmados";

fn admitted() -> Inspection {
    Inspection::Admitted {
        previous_signatures: false,
        page_count: Some(3),
    }
}

fn entry(input: &str, inside: Option<(&str, &str)>) -> MassEntry {
    MassEntry {
        id: "asa".to_owned(),
        input: PathBuf::from(input),
        inside: inside.map(|(entered, relative)| (entered.to_owned(), PathBuf::from(relative))),
        inspection: admitted(),
        included: true,
    }
}

fn first_landing(document: &MassDocument) -> PathBuf {
    document
        .landing_candidates()
        .next()
        .expect("hay al menos un nombre")
}

#[test]
fn a_host_file_lands_beside_its_original_when_the_mode_allows_it() {
    let document = entry("/home/quien/Contratos/x.pdf", Some(("Contratos", "x.pdf")))
        .landing_in(Path::new(DESTINATION), true);

    assert_eq!(
        first_landing(&document),
        Path::new("/home/quien/Contratos/x-firmado.pdf")
    );
}

#[test]
fn a_file_inside_a_folder_of_the_portal_lands_in_the_destination_with_its_subfolders() {
    let document = entry(
        "/run/user/1000/doc/1e8b83b9/Contratos/2024/x.pdf",
        Some(("Contratos", "2024/x.pdf")),
    )
    .landing_in(Path::new(DESTINATION), true);

    assert_eq!(
        first_landing(&document),
        Path::new("/home/quien/Firmados/Contratos/2024/x-firmado.pdf")
    );
}

#[test]
fn a_loose_file_of_the_portal_lands_at_the_root_of_the_destination() {
    let document =
        entry("/run/user/1000/doc/1e8b83b9/x.pdf", None).landing_in(Path::new(DESTINATION), true);

    assert_eq!(
        first_landing(&document),
        Path::new("/home/quien/Firmados/x-firmado.pdf")
    );
}

#[test]
fn in_the_destination_mode_a_host_folder_keeps_its_structure() {
    let document = entry(
        "/home/quien/Contratos/2024/x.pdf",
        Some(("Contratos", "2024/x.pdf")),
    )
    .landing_in(Path::new(DESTINATION), false);

    assert_eq!(
        first_landing(&document),
        Path::new("/home/quien/Firmados/Contratos/2024/x-firmado.pdf")
    );
}

#[test]
fn the_folder_shown_is_the_one_that_entered_and_its_path_inside_never_the_portal() {
    let nested = entry(
        "/run/user/1000/doc/1e8b83b9/Contratos/2024/x.pdf",
        Some(("Contratos", "2024/x.pdf")),
    );
    let loose = entry("/run/user/1000/doc/1e8b83b9/x.pdf", None);

    assert_eq!(
        nested.shown_folder(),
        Some(Path::new("Contratos").join("2024").display().to_string())
    );
    assert_eq!(loose.shown_folder(), None);
}
