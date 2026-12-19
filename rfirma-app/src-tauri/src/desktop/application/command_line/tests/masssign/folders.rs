use super::*;

fn in_a_folder(files: &FilesInMemory, paths: &[&str]) {
    for path in paths {
        files
            .files
            .borrow_mut()
            .insert(PathBuf::from(path), A_PDF.to_vec());
    }
}

#[test]
fn a_folder_enters_whole_and_recursive_and_what_is_not_a_pdf_is_counted() {
    let files = FilesInMemory::default();
    in_a_folder(&files, &["/contratos/a.pdf", "/contratos/2024/b.pdf"]);
    files
        .files
        .borrow_mut()
        .insert(PathBuf::from("/contratos/2024/notas.xml"), AN_XML.to_vec());

    let outcome = masssigned(
        &["masssign", "-i", "/contratos", "-alias", "yo", "-json"],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert!(files.at("/contratos/a-firmado.pdf").is_some());
    assert!(files.at("/contratos/2024/b-firmado.pdf").is_some());
    assert_eq!(the_json_of(&outcome)["skipped"], 1);
}

#[test]
fn a_document_that_enters_twice_is_signed_once() {
    let files = pdfs(&[A]);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &["masssign", "-i", A, "-i", "/carpeta", "-alias", "yo"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert_eq!(*signer.signed.borrow(), vec![PathBuf::from(A)]);
}

#[test]
fn with_an_output_folder_the_structure_of_the_entered_folders_is_kept() {
    let files = FilesInMemory {
        folders: vec![PathBuf::from("/destino")],
        ..FilesInMemory::default()
    };
    in_a_folder(&files, &["/contratos/2024/x.pdf", "/suelto.pdf"]);

    let outcome = masssigned(
        &[
            "masssign",
            "-i",
            "/contratos",
            "-i",
            "/suelto.pdf",
            "-o",
            "/destino",
            "-alias",
            "yo",
        ],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert!(files.at("/destino/contratos/2024/x-firmado.pdf").is_some());
    assert!(files.at("/destino/suelto-firmado.pdf").is_some());
    assert_eq!(files.at("/contratos/2024/x-firmado.pdf"), None);
}

#[test]
fn namesakes_against_the_disk_and_against_the_batch_are_numbered() {
    let files = FilesInMemory {
        folders: vec![PathBuf::from("/destino")],
        ..FilesInMemory::default()
    };
    in_a_folder(&files, &["/uno/x.pdf", "/dos/x.pdf"]);
    files.files.borrow_mut().insert(
        PathBuf::from("/destino/x-firmado.pdf"),
        b"de antes".to_vec(),
    );

    let outcome = masssigned(
        &[
            "masssign",
            "-i",
            "/uno/x.pdf",
            "-i",
            "/dos/x.pdf",
            "-o",
            "/destino",
            "-alias",
            "yo",
        ],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, SUCCEEDED, "{}", said(&outcome));
    assert_eq!(
        files.at("/destino/x-firmado.pdf").as_deref(),
        Some(&b"de antes"[..])
    );
    assert!(files.at("/destino/x-firmado-2.pdf").is_some());
    assert!(files.at("/destino/x-firmado-3.pdf").is_some());
}

#[test]
fn an_output_folder_that_does_not_exist_fails_before_signing() {
    let files = pdfs(&[A]);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &["masssign", "-i", A, "-o", "/no-existe", "-alias", "yo"],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, FAILED, "{}", said(&outcome));
    assert!(signer.signed.borrow().is_empty());
}

#[test]
fn an_output_folder_inside_an_entered_folder_is_refused() {
    let files = FilesInMemory {
        folders: vec![PathBuf::from("/contratos/firmados")],
        ..FilesInMemory::default()
    };
    in_a_folder(&files, &["/contratos/a.pdf"]);
    let signer = BatchSigner::default();

    let outcome = masssigned(
        &[
            "masssign",
            "-i",
            "/contratos",
            "-o",
            "/contratos/firmados",
            "-alias",
            "yo",
        ],
        &files,
        &signer,
    );

    assert_eq!(outcome.exit_code, REFUSED, "{}", said(&outcome));
    assert!(signer.signed.borrow().is_empty());
}

#[test]
fn an_unreadable_subfolder_is_named_and_the_rest_of_the_folder_is_still_signed() {
    let files = FilesInMemory {
        unreadable: vec![PathBuf::from("/contratos/cerrada")],
        ..FilesInMemory::default()
    };
    in_a_folder(&files, &["/contratos/a.pdf", "/contratos/cerrada/b.pdf"]);
    let terminal = ReportingTerminal::default();

    let outcome = masssigned_with(
        &["masssign", "-i", "/contratos", "-alias", "yo"],
        &files,
        &BatchSigner::default(),
        &terminal,
    );

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{}", said(&outcome));
    assert!(files.at("/contratos/a-firmado.pdf").is_some());
    assert!(
        terminal
            .reported
            .borrow()
            .iter()
            .any(|line| line.contains("no se ha podido recorrer /contratos/cerrada")),
        "{:?}",
        terminal.reported.borrow()
    );
}

#[test]
fn a_folder_that_only_holds_an_unreadable_subfolder_says_so_before_failing() {
    let files = FilesInMemory {
        unreadable: vec![PathBuf::from("/contratos/cerrada")],
        ..FilesInMemory::default()
    };
    in_a_folder(&files, &["/contratos/cerrada/b.pdf"]);

    let outcome = masssigned(
        &["masssign", "-i", "/contratos", "-alias", "yo"],
        &files,
        &BatchSigner::default(),
    );

    assert_eq!(outcome.exit_code, FAILED, "{}", said(&outcome));
    assert!(
        said(&outcome).contains("no se ha podido recorrer /contratos/cerrada"),
        "{}",
        said(&outcome)
    );
}
