use std::path::{Path, PathBuf};

use super::*;

const OUTPUT: &str = "/home/quien/Salida";

fn a_disk_with_an_output_folder() -> InMemoryFiles {
    a_disk().with_folder(OUTPUT)
}

fn planned_with(memory: &Memory, files: &InMemoryFiles, list: &MassSigningList) -> MassSigning {
    planned(
        memory,
        files,
        Path::new("/home/quien/Documentos"),
        &listed_now(list),
    )
    .expect("el destino existe")
    .0
}

#[test]
fn the_folder_chosen_for_this_batch_receives_the_signed_with_the_structure_of_what_entered() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);

    chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list)
        .expect("se elige")
        .expect("no se cerró");

    let signing = planned_with(&memory, &files, &list);
    assert_eq!(
        first_landing_of(&signing, 0),
        Path::new("/home/quien/Salida/Contratos/2024/b-firmado.pdf")
    );
}

#[test]
fn the_documents_inside_the_chosen_folder_leave_the_list_and_do_not_enter_again() {
    let files = a_disk()
        .with_folder("/home/quien/Contratos/Firmados")
        .with_file("/home/quien/Contratos/Firmados/a-firmado.pdf", A_PDF);
    let list = a_folder_listed(&files);

    let listed = chosen_destination(
        &ChoosingDialog::folder("/home/quien/Contratos/Firmados"),
        &files,
        &list,
    )
    .expect("se elige")
    .expect("no se cerró");
    let dropped_again = dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/Contratos/Firmados")],
        &admitted,
    )
    .expect("se añade");

    let kept = [
        "/home/quien/Contratos/2024/b.pdf",
        "/home/quien/Contratos/a.pdf",
    ];
    assert_eq!(names(&listed), kept);
    assert_eq!(names(&dropped_again), kept);
}

#[test]
fn what_a_chosen_folder_left_out_enters_again_once_another_folder_is_chosen() {
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);

    for folder in ["/home/quien/Contratos/2024", OUTPUT] {
        chosen_destination(&ChoosingDialog::folder(folder), &files, &list)
            .expect("se elige")
            .expect("no se cerró");
    }
    let dropped_again = dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/Contratos")],
        &admitted,
    )
    .expect("se añade");

    assert_eq!(
        names(&dropped_again),
        [
            "/home/quien/Contratos/a.pdf",
            "/home/quien/Contratos/2024/b.pdf",
        ]
    );
}

#[test]
fn with_a_chosen_folder_nothing_lands_beside_its_original() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);

    let listed = chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list)
        .expect("se elige")
        .expect("no se cerró");

    assert_eq!(beside_the_originals(&memory, &listed), 0);
}

#[test]
fn the_destination_shown_is_the_chosen_folder_and_the_preference_without_one() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::InTheDestinationFolder, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);
    let documents_folder = Path::new("/home/quien/Documentos");
    let before = destination_of(&memory, documents_folder, &listed_now(&list));

    chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list)
        .expect("se elige")
        .expect("no se cerró");

    assert_eq!(before.path(), Path::new(DESTINATION));
    assert_eq!(
        destination_of(&memory, documents_folder, &listed_now(&list)).path(),
        Path::new(OUTPUT)
    );
}

#[test]
fn closing_the_folder_selector_changes_nothing() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::InTheDestinationFolder, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);
    let before = listed_now(&list);

    let closed = chosen_destination(&ChoosingDialog::closed(), &files, &list).expect("contesta");

    assert_eq!(closed, None);
    assert_eq!(listed_now(&list), before);
    assert_eq!(
        destination_of(&memory, Path::new("/home/quien/Documentos"), &before).path(),
        Path::new(DESTINATION)
    );
}

#[test]
fn the_chosen_folder_leaves_the_preference_alone_and_is_forgotten_for_the_next_batch() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);
    chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list)
        .expect("se elige")
        .expect("no se cerró");

    restarted(&list);
    dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/Contratos")],
        &admitted,
    )
    .expect("se añade");

    assert_eq!(
        memory.destination_mode(),
        DestinationMode::NextToTheOriginal
    );
    assert_eq!(
        memory
            .chosen_destination()
            .map(|folder| folder.path().to_path_buf()),
        Some(PathBuf::from(DESTINATION))
    );
    assert_eq!(
        first_landing_of(&planned_with(&memory, &files, &list), 0),
        Path::new("/home/quien/Contratos/2024/b-firmado.pdf")
    );
}

#[test]
fn retrying_keeps_the_chosen_folder() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);
    chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list)
        .expect("se elige")
        .expect("no se cerró");
    begun(&list).expect("empieza");
    finished(
        &list,
        &a_report_where(
            "/home/quien/Contratos/a.pdf",
            "/home/quien/Contratos/2024/b.pdf",
            false,
        ),
    );

    retried(&list).expect("se reintenta");

    assert_eq!(
        first_landing_of(&planned_with(&memory, &files, &list), 0),
        Path::new("/home/quien/Salida/Contratos/2024/b-firmado.pdf")
    );
}

#[test]
fn no_folder_is_chosen_once_the_batch_has_begun() {
    let files = a_disk_with_an_output_folder();
    let list = a_folder_listed(&files);
    begun(&list).expect("empieza");

    assert_eq!(
        chosen_destination(&ChoosingDialog::folder(OUTPUT), &files, &list),
        Err(MassListError::Busy)
    );
}

#[test]
fn a_chosen_folder_that_holds_what_entered_takes_nothing_out_of_the_list() {
    let files = a_disk();
    let list = a_folder_listed(&files);
    dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");

    let listed = chosen_destination(&ChoosingDialog::folder("/home/quien"), &files, &list)
        .expect("se elige")
        .expect("no se cerró");

    assert_eq!(listed.entries.len(), 3);
}

#[test]
fn a_retry_that_signs_nothing_still_opens_the_folder_of_what_was_signed_before() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let list = a_folder_listed(&a_disk());
    let mut report = a_report_where(
        "/home/quien/Contratos/a.pdf",
        "/home/quien/Contratos/2024/b.pdf",
        false,
    );
    finished(&list, &report);
    retried(&list).expect("se reintenta");
    begun(&list).expect("empieza");

    report.outcomes.remove(0);
    finished(&list, &report);

    assert_eq!(
        folder_of_the_signed(&memory, Path::new("/home/quien/Documentos"), &list).path(),
        Path::new("/home/quien/Contratos")
    );
}
