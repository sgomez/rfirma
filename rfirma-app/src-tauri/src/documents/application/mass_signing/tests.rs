use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::*;
use crate::documents::application::documents::OpenedDocuments;
use crate::documents::application::tests::InMemoryFiles;
use crate::documents::domain::destination::{DestinationFolder, DestinationMode};
use crate::documents::domain::mass_signing::DocumentFailure;
use crate::documents::ports::{DialogClues, PortalDialogs};
use crate::signing::adapters::memory::Memory;
use crate::signing::application::configuration_memory::Configuration;
use crate::signing::application::tests::a_memory;

const A_PDF: &[u8] = b"%PDF-1.7\n";
const NOT_A_PDF: &[u8] = b"hola, soy un texto";
const DESTINATION: &str = "/home/quien/Firmados";

struct ChoosingDialog {
    files: Vec<PathBuf>,
    folder: Option<PathBuf>,
    asked: Mutex<Vec<&'static str>>,
}

impl ChoosingDialog {
    fn files(files: &[&str]) -> Self {
        Self {
            files: files.iter().map(PathBuf::from).collect(),
            folder: None,
            asked: Mutex::default(),
        }
    }

    fn folder(folder: &str) -> Self {
        Self {
            files: Vec::new(),
            folder: Some(PathBuf::from(folder)),
            asked: Mutex::default(),
        }
    }

    fn closed() -> Self {
        Self::files(&[])
    }
}

impl PortalDialogs for ChoosingDialog {
    fn pick_file(&self, _clues: &DialogClues) -> Result<Option<PathBuf>, String> {
        unreachable!("la Firma masiva no elige un solo fichero")
    }

    fn pick_files(&self, _clues: &DialogClues) -> Result<Vec<PathBuf>, String> {
        crate::lock(&self.asked).push("ficheros");
        Ok(self.files.clone())
    }

    fn pick_folder(&self, _clues: &DialogClues) -> Result<Option<PathBuf>, String> {
        crate::lock(&self.asked).push("carpeta");
        Ok(self.folder.clone())
    }

    fn save_file(&self, _clues: &DialogClues) -> Result<Option<PathBuf>, String> {
        unreachable!("la Firma masiva no guarda con el diálogo")
    }
}

fn admitted(_bytes: &[u8]) -> Inspection {
    Inspection::Admitted {
        previous_signatures: false,
        page_count: Some(1),
    }
}

fn names(listed: &Listed) -> Vec<String> {
    listed
        .entries
        .iter()
        .map(|entry| entry.input.display().to_string())
        .collect()
}

fn a_disk() -> InMemoryFiles {
    InMemoryFiles::new()
        .with_folder("/home/quien/Contratos")
        .with_folder("/home/quien/Contratos/2024")
        .with_folder(DESTINATION)
        .with_file("/home/quien/Contratos/a.pdf", A_PDF)
        .with_file("/home/quien/Contratos/notas.txt", NOT_A_PDF)
        .with_file("/home/quien/Contratos/2024/b.pdf", A_PDF)
        .with_file("/home/quien/suelto.pdf", A_PDF)
}

#[test]
fn the_files_dialog_lists_the_pdfs_and_only_counts_what_is_not_a_pdf() {
    let files = a_disk();
    let dialog =
        ChoosingDialog::files(&["/home/quien/suelto.pdf", "/home/quien/Contratos/notas.txt"]);
    let list = MassSigningList::default();

    let listed = chosen_files(&dialog, &files, &OpenedDocuments::new(), &list, &admitted)
        .expect("se añade")
        .expect("se eligió algo");

    assert_eq!(*crate::lock(&dialog.asked), ["ficheros"]);
    assert_eq!(names(&listed), ["/home/quien/suelto.pdf"]);
    assert_eq!(listed.skipped, 1);
    assert_eq!(listed.entries[0].inside, None);
}

#[test]
fn the_folder_dialog_walks_its_subfolders_and_remembers_the_folder_that_entered() {
    let files = a_disk();
    let dialog = ChoosingDialog::folder("/home/quien/Contratos");
    let list = MassSigningList::default();

    let listed = chosen_folder(&dialog, &files, &OpenedDocuments::new(), &list, &admitted)
        .expect("se añade")
        .expect("se eligió algo");

    assert_eq!(*crate::lock(&dialog.asked), ["carpeta"]);
    assert_eq!(
        names(&listed),
        [
            "/home/quien/Contratos/2024/b.pdf",
            "/home/quien/Contratos/a.pdf"
        ]
    );
    assert_eq!(listed.skipped, 1);
    assert_eq!(
        listed.entries[0].shown_folder(),
        Some(Path::new("Contratos").join("2024").display().to_string())
    );
}

#[test]
fn a_dialog_closed_without_choosing_leaves_the_list_as_it_was() {
    let files = a_disk();
    let list = MassSigningList::default();

    let listed = chosen_files(
        &ChoosingDialog::closed(),
        &files,
        &OpenedDocuments::new(),
        &list,
        &admitted,
    )
    .expect("no falla");

    assert_eq!(listed, None);
    assert!(listed_now(&list).entries.is_empty());
}

#[test]
fn a_mixed_drop_adds_files_and_folders_without_listing_anything_twice() {
    let files = a_disk();
    let list = MassSigningList::default();
    let opened = OpenedDocuments::new();
    dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/Contratos/a.pdf")],
        &admitted,
    )
    .expect("se añade");

    let listed = dropped(
        &files,
        &opened,
        &list,
        &[
            PathBuf::from("/home/quien/suelto.pdf"),
            PathBuf::from("/home/quien/Contratos"),
        ],
        &admitted,
    )
    .expect("se añade");

    assert_eq!(
        names(&listed),
        [
            "/home/quien/Contratos/a.pdf",
            "/home/quien/suelto.pdf",
            "/home/quien/Contratos/2024/b.pdf"
        ]
    );
    assert_eq!(listed.skipped, 1);
}

#[test]
fn every_document_of_the_list_gets_a_handle_to_read_it_without_its_path() {
    let files = a_disk();
    let opened = OpenedDocuments::new();
    let list = MassSigningList::default();

    let listed = dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");

    let document =
        crate::documents::application::documents::opened_document(&opened, &listed.entries[0].id)
            .expect("el asa nombra el documento");
    assert_eq!(document.reading_path(), Path::new("/home/quien/suelto.pdf"));
    assert!(!document.is_remembered());
}

#[test]
fn what_cannot_be_read_stays_in_the_list_with_its_reason() {
    let files = a_disk().with_unreadable("/home/quien/suelto.pdf");
    let list = MassSigningList::default();

    let listed = dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");

    assert!(matches!(
        &listed.entries[0].inspection,
        Inspection::Rejected(DocumentFailure { situation, .. }) if situation == "documentUnreadable"
    ));
}

#[test]
fn nothing_enters_the_list_once_the_batch_has_begun() {
    let files = a_disk();
    let opened = OpenedDocuments::new();
    let list = MassSigningList::default();
    dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");
    begun(&list).expect("empieza");

    let refused = dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/Contratos/a.pdf")],
        &admitted,
    );

    assert_eq!(refused, Err(MassListError::Busy));
    assert_eq!(listed_now(&list).entries.len(), 1);
}

#[test]
fn signing_other_documents_empties_the_list_and_reviews_again() {
    let files = a_disk();
    let opened = OpenedDocuments::new();
    let list = MassSigningList::default();
    dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");
    begun(&list).expect("empieza");
    finished(
        &list,
        &MassSigningReport {
            outcomes: Vec::new(),
            skipped: 0,
            stopped: false,
        },
    );

    restarted(&list);
    let listed = dropped(
        &files,
        &opened,
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("vuelve a admitir");

    assert_eq!(names(&listed), ["/home/quien/suelto.pdf"]);
    assert_eq!(listed.phase, MassPhase::Reviewing);
}

#[test]
fn an_empty_list_does_not_begin() {
    assert_eq!(
        begun(&MassSigningList::default()),
        Err(MassListError::Empty)
    );
}

#[test]
fn several_files_or_any_folder_are_a_mass_signing_but_a_single_pdf_is_not() {
    let files = a_disk();
    let one = [PathBuf::from("/home/quien/suelto.pdf")];
    let two = [
        PathBuf::from("/home/quien/suelto.pdf"),
        PathBuf::from("/home/quien/Contratos/a.pdf"),
    ];
    let a_folder = [PathBuf::from("/home/quien/Contratos")];

    assert!(!is_for_mass_signing(&files, &one));
    assert!(is_for_mass_signing(&files, &two));
    assert!(is_for_mass_signing(&files, &a_folder));
}

#[test]
fn dragging_one_file_would_open_it_and_several_or_a_folder_the_mass_signing() {
    let files = a_disk();
    let one = [PathBuf::from("/home/quien/suelto.pdf")];
    let two = [one[0].clone(), PathBuf::from("/home/quien/Contratos/a.pdf")];
    let folder = [PathBuf::from("/home/quien/Contratos")];

    assert_eq!(dragged(&files, &one), Some(Dragged::One));
    assert_eq!(dragged(&files, &two), Some(Dragged::Several));
    assert_eq!(dragged(&files, &folder), Some(Dragged::Several));
    assert_eq!(dragged(&files, &[]), None);
}

#[test]
fn the_open_dialog_gives_one_pdf_to_its_tab_and_several_to_the_mass_signing() {
    let pick = |paths: &[&str]| chosen_to_open(&ChoosingDialog::files(paths), &DialogClues::new());
    let (a, b) = ("/home/quien/a.pdf", "/home/quien/b.pdf");

    assert_eq!(pick(&[a]), Ok(ToOpen::One(PathBuf::from(a))));
    assert_eq!(
        pick(&[a, b]),
        Ok(ToOpen::Several(vec![PathBuf::from(a), PathBuf::from(b)]))
    );
    assert_eq!(pick(&[]), Ok(ToOpen::Nothing));
}

fn a_memory_in(mode: DestinationMode, home: &Path) -> Memory {
    let memory = a_memory(home);
    memory
        .remember_configuration(&Configuration {
            destination: Some(DestinationFolder::at(DESTINATION)),
            destination_mode: mode,
            ..Configuration::default()
        })
        .expect("se guarda");
    memory
}

fn first_landing_of(signing: &MassSigning, index: usize) -> PathBuf {
    let files = InMemoryFiles::new();
    let written = std::cell::RefCell::new(Vec::new());
    crate::documents::domain::mass_signing::signed_one_by_one(
        &MassSigning::of(vec![signing.documents()[index].clone()], 0),
        &mut WritingSteps(&files, &written),
    )
    .expect("se firma");
    written.into_inner().remove(0)
}

struct WritingSteps<'a>(&'a InMemoryFiles, &'a std::cell::RefCell<Vec<PathBuf>>);

impl crate::documents::domain::mass_signing::MassSigningSteps for WritingSteps<'_> {
    fn signed(
        &mut self,
        _document: &crate::documents::domain::mass_signing::MassDocument,
    ) -> Result<Vec<u8>, crate::documents::domain::mass_signing::StepFailure> {
        Ok(b"%PDF-firmado".to_vec())
    }

    fn write_new(
        &mut self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), crate::documents::domain::mass_signing::WriteRefusal> {
        self.1.borrow_mut().push(path.to_path_buf());
        self.0.write_new(path, bytes)
    }

    fn finished(
        &mut self,
        _position: usize,
        _total: usize,
        _outcome: &crate::documents::domain::mass_signing::DocumentOutcome,
    ) {
    }
}

#[test]
fn under_the_flatpak_a_folder_of_the_portal_lands_in_the_destination_with_its_subfolders() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = InMemoryFiles::new()
        .with_folder(DESTINATION)
        .with_folder("/run/user/1000/doc/1e8b83b9/Contratos")
        .with_folder("/run/user/1000/doc/1e8b83b9/Contratos/2024")
        .with_file("/run/user/1000/doc/1e8b83b9/Contratos/2024/b.pdf", A_PDF);
    let list = MassSigningList::default();
    dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/run/user/1000/doc/1e8b83b9/Contratos")],
        &admitted,
    )
    .expect("se añade");

    let (signing, destination) = planned(
        &memory,
        &files,
        Path::new("/home/quien/Documentos"),
        &listed_now(&list),
    )
    .expect("el destino existe");

    assert_eq!(destination.path(), Path::new(DESTINATION));
    assert_eq!(
        first_landing_of(&signing, 0),
        Path::new("/home/quien/Firmados/Contratos/2024/b-firmado.pdf")
    );
}

#[test]
fn beside_the_original_a_host_document_lands_in_its_own_folder() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::NextToTheOriginal, home.path());
    let files = a_disk();
    let list = MassSigningList::default();
    dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/Contratos")],
        &admitted,
    )
    .expect("se añade");

    let (signing, _) = planned(
        &memory,
        &files,
        Path::new("/home/quien/Documentos"),
        &listed_now(&list),
    )
    .expect("el destino existe");

    assert_eq!(
        first_landing_of(&signing, 0),
        Path::new("/home/quien/Contratos/2024/b-firmado.pdf")
    );
}

#[test]
fn the_destination_folder_has_to_exist_before_the_pin_and_is_never_created() {
    let home = tempfile::tempdir().expect("hay temporal");
    let memory = a_memory_in(DestinationMode::InTheDestinationFolder, home.path());
    let files = InMemoryFiles::new().with_file("/home/quien/suelto.pdf", A_PDF);
    let list = MassSigningList::default();
    dropped(
        &files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/suelto.pdf")],
        &admitted,
    )
    .expect("se añade");

    let refused = planned(
        &memory,
        &files,
        Path::new("/home/quien/Documentos"),
        &listed_now(&list),
    );

    assert!(matches!(refused, Err(DocumentError::Destination(_))));
}

fn included(listed: &Listed) -> Vec<String> {
    listed
        .entries
        .iter()
        .filter(|entry| entry.included)
        .map(|entry| entry.input.display().to_string())
        .collect()
}

fn a_folder_listed(files: &InMemoryFiles) -> MassSigningList {
    let list = MassSigningList::default();
    dropped(
        files,
        &OpenedDocuments::new(),
        &list,
        &[PathBuf::from("/home/quien/Contratos")],
        &admitted,
    )
    .expect("se añade");
    list
}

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

fn ids_of(listed: &Listed, inputs: &[&str]) -> Vec<String> {
    listed
        .entries
        .iter()
        .filter(|entry| inputs.iter().any(|input| entry.input == Path::new(input)))
        .map(|entry| entry.id.clone())
        .collect()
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

fn a_report_where(signed: &str, unsigned: &str, stopped: bool) -> MassSigningReport {
    use crate::documents::domain::mass_signing::DocumentOutcome;
    MassSigningReport {
        outcomes: vec![
            DocumentOutcome {
                input: PathBuf::from(signed),
                result: Ok(PathBuf::from(DESTINATION).join("firmado.pdf")),
                warnings: Vec::new(),
            },
            DocumentOutcome {
                input: PathBuf::from(unsigned),
                result: Err(DocumentFailure {
                    situation: "cancelled".to_owned(),
                    detail: "detenida".to_owned(),
                }),
                warnings: Vec::new(),
            },
        ],
        skipped: 0,
        stopped,
    }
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

mod destination;
