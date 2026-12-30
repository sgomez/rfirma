//! Pruebas de la carpeta en la que se abre el diálogo de sede, al guardar, al cargar y al descargar.

use std::path::PathBuf;

use crate::site::application::errand::*;

fn saving_from(declared: Option<&str>) -> SavingConsent {
    SavingConsent {
        data: Vec::new(),
        title: None,
        filename: None,
        extensions: Vec::new(),
        description: None,
        starting_folder: declared.map(str::to_owned),
        signer_der: None,
    }
}

fn loading_from(declared: Option<&str>) -> LoadingConsent {
    LoadingConsent {
        title: None,
        filename: None,
        extensions: Vec::new(),
        description: None,
        starting_folder: declared.map(str::to_owned),
        multiple: false,
        to_sign: None,
    }
}

const DECLARED: &str = "/tmp/sede";
const DESTINATION: &str = "/home/persona/Firmados";
const HOME: &str = "/home/persona";

fn folders(destination: Option<&str>, home: Option<&str>) -> KnownFolders {
    KnownFolders {
        destination: destination.map(PathBuf::from),
        home: home.map(PathBuf::from),
    }
}

#[track_caller]
fn assert_every_dialog_opens_in(
    declared: Option<&str>,
    folders: &KnownFolders,
    expected: Option<&str>,
) {
    let expected = expected.map(PathBuf::from);

    assert_eq!(saving_from(declared).dialog_folder(folders), expected);
    assert_eq!(loading_from(declared).dialog_folder(folders), expected);
}

#[test]
fn the_folder_the_site_declared_wins_over_the_others() {
    let folders = folders(Some(DESTINATION), Some(HOME));

    assert_every_dialog_opens_in(Some(DECLARED), &folders, Some(DECLARED));
}

#[test]
fn without_a_declared_folder_the_dialog_opens_in_the_destination_folder() {
    let folders = folders(Some(DESTINATION), Some(HOME));

    assert_every_dialog_opens_in(None, &folders, Some(DESTINATION));
    assert_eq!(folders.download_folder(), Some(PathBuf::from(DESTINATION)));
}

#[test]
fn without_a_destination_folder_the_dialog_opens_in_the_home_folder() {
    let folders = folders(None, Some(HOME));

    assert_every_dialog_opens_in(None, &folders, Some(HOME));
    assert_eq!(folders.download_folder(), Some(PathBuf::from(HOME)));
}

#[test]
fn without_any_known_folder_the_dialog_gets_none() {
    let folders = folders(None, None);

    assert_every_dialog_opens_in(None, &folders, None);
    assert_eq!(folders.download_folder(), None);
}
