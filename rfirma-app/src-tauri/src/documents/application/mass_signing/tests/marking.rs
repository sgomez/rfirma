use super::*;

#[test]
fn every_admitted_document_enters_marked_and_a_rejected_one_never() {
    let files = a_disk().with_unreadable("/home/quien/suelto.pdf");
    let list = MassSigningList::default();

    let listed = dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[
            PathBuf::from("/home/quien/suelto.pdf"),
            PathBuf::from("/home/quien/Contratos/a.pdf"),
        ],
        &admitted,
    )
    .expect("se añade");

    assert_eq!(included(&listed), ["/home/quien/Contratos/a.pdf"]);
}

#[test]
fn a_set_of_documents_is_unmarked_and_marked_back_in_the_revised_list() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    let subfolder = ids_of(&listed_now(&list), &["/home/quien/Contratos/2024/b.pdf"]);

    let unmarked = marked(&list, &subfolder, false).expect("se desmarca");
    let marked_back = marked(&list, &subfolder, true).expect("se marca");

    assert_eq!(included(&unmarked), ["/home/quien/Contratos/a.pdf"]);
    assert_eq!(
        included(&marked_back),
        [
            "/home/quien/Contratos/2024/b.pdf",
            "/home/quien/Contratos/a.pdf"
        ]
    );
}

#[test]
fn a_rejected_document_is_never_marked() {
    let files = a_disk().with_unreadable("/home/quien/Contratos/a.pdf");
    let list = a_folder_listed(&files);
    let everything = ids_of(
        &listed_now(&list),
        &[
            "/home/quien/Contratos/a.pdf",
            "/home/quien/Contratos/2024/b.pdf",
        ],
    );

    let listed = marked(&list, &everything, true).expect("se marca");

    assert_eq!(included(&listed), ["/home/quien/Contratos/2024/b.pdf"]);
}

#[test]
fn nothing_is_marked_once_the_batch_has_begun() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    let everything = ids_of(&listed_now(&list), &["/home/quien/Contratos/a.pdf"]);
    begun(&list).expect("empieza");

    assert_eq!(marked(&list, &everything, false), Err(MassListError::Busy));
}

#[test]
fn only_what_is_marked_is_planned_for_signing() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::InTheDestinationFolder, home.path());
    let files = a_disk();
    let list = a_folder_listed(&files);
    let left_out = ids_of(&listed_now(&list), &["/home/quien/Contratos/a.pdf"]);
    marked(&list, &left_out, false).expect("se desmarca");

    let (signing, _) = planned(
        &memory,
        &files,
        Path::new("/home/quien/Documentos"),
        &listed_now(&list),
    )
    .expect("el destino existe");

    let inputs: Vec<_> = signing.documents().iter().map(|d| d.input()).collect();
    assert_eq!(inputs, [Path::new("/home/quien/Contratos/2024/b.pdf")]);
}

#[test]
fn a_list_with_nothing_marked_does_not_begin() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    let everything = ids_of(
        &listed_now(&list),
        &[
            "/home/quien/Contratos/a.pdf",
            "/home/quien/Contratos/2024/b.pdf",
        ],
    );
    marked(&list, &everything, false).expect("se desmarca");

    assert_eq!(begun(&list), Err(MassListError::Empty));
}

#[test]
fn retrying_reviews_the_same_list_with_only_the_unsigned_marked() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    begun(&list).expect("empieza");
    finished(
        &list,
        &a_report_where(
            "/home/quien/Contratos/a.pdf",
            "/home/quien/Contratos/2024/b.pdf",
            false,
        ),
    );

    let listed = retried(&list).expect("se reintenta");

    assert_eq!(listed.phase, MassPhase::Reviewing);
    assert_eq!(listed.entries.len(), 2);
    assert_eq!(included(&listed), ["/home/quien/Contratos/2024/b.pdf"]);
}

#[test]
fn a_stopped_batch_retries_what_was_left_unsigned() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    begun(&list).expect("empieza");
    finished(
        &list,
        &a_report_where(
            "/home/quien/Contratos/2024/b.pdf",
            "/home/quien/Contratos/a.pdf",
            true,
        ),
    );

    let listed = retried(&list).expect("se reintenta");

    assert_eq!(included(&listed), ["/home/quien/Contratos/a.pdf"]);
}

#[test]
fn nothing_is_retried_while_the_batch_is_signing() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    begun(&list).expect("empieza");

    assert_eq!(retried(&list), Err(MassListError::Busy));
}
