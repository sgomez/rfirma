use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::adapters::rubric::RubricStore;
use super::application::documents::{remember_the_folder, OpenedDocuments};
use super::application::single_destination::SingleDestinations;
use super::application::tests::{InMemoryFiles, SavingDialog};
use super::domain::destination::{DestinationFolder, DestinationMode, FolderFact};
use super::domain::document::Document;
use super::domain::error::DocumentError;
use super::domain::mass_signing::{
    signed_one_by_one, DocumentOutcome, Inspection, MassDocument, MassSigningSteps, StepFailure,
    WriteRefusal,
};
use super::ports::{DocumentFiles, DocumentsMemory};
use super::DocumentsRoot;
use crate::signing::adapters::memory::Memory;
use crate::signing::application::configuration_memory::Configuration;
use crate::signing::application::tests::a_memory;

const DOCUMENTS: &str = "/home/quien/Documentos";
const CONTRACTS: &str = "/home/quien/Contratos";
const THE_CONTRACT: &str = "/home/quien/Contratos/contrato.pdf";
const A_PORTAL_DOCUMENT: &str = "/run/user/1000/doc/1e8b83b9/contrato.pdf";
const SIGNED: &[u8] = b"%PDF-firmado";

struct Desk {
    root: DocumentsRoot,
    files: Arc<InMemoryFiles>,
    memory: Arc<Memory>,
    _home: tempfile::TempDir,
}

fn a_desk(mode: DestinationMode, files: InMemoryFiles, dialog: SavingDialog) -> Desk {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = Arc::new(a_memory(home.path()));
    memory
        .remember_configuration(&Configuration {
            destination: Some(DestinationFolder::at(DOCUMENTS)),
            destination_mode: mode,
            ..Configuration::default()
        })
        .expect("deberia guardarse");
    let files = Arc::new(files);
    let root = DocumentsRoot {
        documents_folder: DOCUMENTS.into(),
        rubric: RubricStore::at(home.path().join("rubrica.png")),
        opened: OpenedDocuments::new(),
        single_destinations: SingleDestinations::new(),
        memory: memory.clone(),
        files: files.clone(),
        portal: Arc::new(dialog),
        mass: Default::default(),
        dropped_for_mass_signing: Default::default(),
    };
    Desk {
        root,
        files,
        memory,
        _home: home,
    }
}

fn a_disk() -> InMemoryFiles {
    InMemoryFiles::new()
        .with_folder(DOCUMENTS)
        .with_folder(CONTRACTS)
        .with_file(THE_CONTRACT, b"%PDF-1.4\n")
}

fn next_to_the_original(files: InMemoryFiles) -> Desk {
    a_desk(
        DestinationMode::NextToTheOriginal,
        files,
        SavingDialog::closed(),
    )
}

#[test]
fn next_to_the_original_a_document_with_a_direct_path_lands_in_its_own_folder() {
    let desk = next_to_the_original(a_disk());

    let (landing, told) = desk
        .root
        .deliver(&Document::opened(THE_CONTRACT), SIGNED, None)
        .expect("cae");

    assert_eq!(
        landing,
        Path::new("/home/quien/Contratos/contrato-firmado.pdf")
    );
    assert_eq!(told.folder, "Contratos");
    assert_eq!(desk.files.written(&landing), Some(SIGNED.to_vec()));
    assert_eq!(desk.files.count_in(Path::new(DOCUMENTS)), 0);
}

#[test]
fn next_to_the_original_a_document_from_the_portal_lands_in_the_destination_folder() {
    let desk = next_to_the_original(a_disk());

    let (landing, told) = desk
        .root
        .deliver(&Document::opened(A_PORTAL_DOCUMENT), SIGNED, None)
        .expect("cae");

    assert_eq!(
        landing,
        Path::new("/home/quien/Documentos/contrato-firmado.pdf")
    );
    assert_eq!(told.folder, "Documentos");
}

#[test]
fn in_the_destination_folder_a_document_with_a_direct_path_lands_there() {
    let desk = a_desk(
        DestinationMode::InTheDestinationFolder,
        a_disk(),
        SavingDialog::closed(),
    );
    let document = Document::opened(THE_CONTRACT);

    let footer = desk
        .root
        .where_it_lands(&document, None)
        .expect("se anuncia");
    let (landing, _) = desk.root.deliver(&document, SIGNED, None).expect("cae");

    assert_eq!(footer.folder, "Documentos");
    assert_eq!(
        landing,
        Path::new("/home/quien/Documentos/contrato-firmado.pdf")
    );
    assert_eq!(
        desk.files.count_in(Path::new(CONTRACTS)),
        1,
        "solo el original"
    );
}

#[test]
fn the_footer_and_the_writing_share_the_folder_next_to_the_original() {
    let desk = next_to_the_original(a_disk());
    let document = Document::opened(THE_CONTRACT);

    let footer = desk
        .root
        .where_it_lands(&document, None)
        .expect("se anuncia");
    let (_, told) = desk.root.deliver(&document, SIGNED, None).expect("cae");

    assert!(footer.writable);
    assert_eq!(footer.folder, told.folder);
    assert_eq!(footer.name.as_deref(), Some(told.name.as_str()));
}

#[test]
fn a_second_signature_next_to_the_original_is_numbered() {
    let desk = next_to_the_original(a_disk());
    let document = Document::opened(THE_CONTRACT);

    desk.root
        .deliver(&document, b"la primera", None)
        .expect("cae");
    let (_, second) = desk
        .root
        .deliver(&document, b"la segunda", None)
        .expect("cae tambien");

    assert_eq!(second.name, "contrato-firmado-2.pdf");
    assert_eq!(
        desk.files
            .written(Path::new("/home/quien/Contratos/contrato-firmado.pdf")),
        Some(b"la primera".to_vec())
    );
}

#[test]
fn a_file_appearing_at_the_expected_name_before_saving_is_not_overwritten() {
    let taken = "/home/quien/Contratos/contrato-firmado.pdf";
    let files = a_disk().with_file_appearing_at_write(taken, b"ajeno");
    let desk = next_to_the_original(files);
    let document = Document::opened(THE_CONTRACT);

    let (landing, told) = desk.root.deliver(&document, SIGNED, None).expect("cae");

    assert_eq!(told.name, "contrato-firmado-2.pdf");
    assert_eq!(
        landing,
        Path::new("/home/quien/Contratos/contrato-firmado-2.pdf")
    );
    assert_eq!(
        desk.files.written(Path::new(taken)),
        Some(b"ajeno".to_vec())
    );
    assert_eq!(desk.files.written(&landing), Some(SIGNED.to_vec()));
}

#[test]
fn a_failed_write_next_to_the_original_is_told_as_unwritable() {
    let files = a_disk().with_new_files_refused("disco lleno");
    let desk = next_to_the_original(files);

    let refused = desk
        .root
        .deliver(&Document::opened(THE_CONTRACT), SIGNED, None);

    assert!(matches!(
        refused,
        Err(DocumentError::FolderUnwritable(detail)) if detail == "disco lleno"
    ));
}

#[test]
fn an_original_folder_that_cannot_be_written_is_told_in_the_footer_and_never_created() {
    let files = InMemoryFiles::new()
        .with_folder(DOCUMENTS)
        .with_file(THE_CONTRACT, b"%PDF-1.4\n");
    let desk = next_to_the_original(files);
    let document = Document::opened(THE_CONTRACT);

    let footer = desk
        .root
        .where_it_lands(&document, None)
        .expect("se anuncia");
    let refused = desk.root.deliver(&document, SIGNED, None);

    assert!(!footer.writable);
    assert_eq!(footer.folder, "Contratos");
    assert!(refused.is_err(), "no cae en otra parte a escondidas");
    assert_eq!(
        desk.files.count_in(Path::new(CONTRACTS)),
        1,
        "solo el original"
    );
    assert_eq!(desk.files.count_in(Path::new(DOCUMENTS)), 0);
}

#[test]
fn telling_the_landing_next_to_the_original_writes_nothing() {
    let desk = next_to_the_original(a_disk());

    let footer = desk
        .root
        .where_it_lands(&Document::opened(THE_CONTRACT), None)
        .expect("se anuncia");

    assert_eq!(footer.name.as_deref(), Some("contrato-firmado.pdf"));
    assert_eq!(
        desk.files.count_in(Path::new(CONTRACTS)),
        1,
        "solo el original"
    );
}

#[test]
fn the_destination_of_a_single_signature_wins_over_the_mode_and_leaves_it_alone() {
    let desk = a_desk(
        DestinationMode::NextToTheOriginal,
        a_disk(),
        SavingDialog::answering("/home/quien/Documentos/acuerdo.pdf"),
    );
    let document = Document::opened(THE_CONTRACT);
    let picked = desk
        .root
        .choose_single_destination(&document)
        .expect("el dialogo contesta")
        .expect("se ha elegido destino");

    let (landing, _) = desk
        .root
        .deliver(&document, SIGNED, Some(&picked.id))
        .expect("cae");

    assert_eq!(landing, Path::new("/home/quien/Documentos/acuerdo.pdf"));
    assert_eq!(
        desk.files.count_in(Path::new(CONTRACTS)),
        1,
        "solo el original"
    );
    assert_eq!(
        desk.memory.destination_mode(),
        DestinationMode::NextToTheOriginal
    );
}

fn choosing(folder: Option<&str>, files: InMemoryFiles) -> Desk {
    let desk = a_desk(
        DestinationMode::NextToTheOriginal,
        files,
        SavingDialog::closed(),
    );
    desk.memory
        .remember_configuration(&Configuration {
            destination: folder.map(DestinationFolder::at),
            ..Configuration::default()
        })
        .expect("deberia guardarse");
    desk
}

#[test]
fn the_chosen_folder_is_told_when_it_exists() {
    let desk = choosing(Some(CONTRACTS), a_disk());

    assert_eq!(desk.root.existing_chosen_folder(), Some(CONTRACTS.into()));
}

#[test]
fn without_a_chosen_folder_the_documents_folder_is_told() {
    let desk = choosing(None, a_disk());

    assert_eq!(desk.root.existing_chosen_folder(), Some(DOCUMENTS.into()));
}

#[test]
fn a_missing_chosen_folder_is_not_told_and_never_created() {
    let missing = "/home/quien/Firmados";
    let desk = choosing(Some(missing), a_disk());

    assert_eq!(desk.root.existing_chosen_folder(), None);
    assert_eq!(
        desk.files.folder_fact(Path::new(missing)),
        FolderFact::Missing
    );
}

#[test]
fn the_last_folder_used_on_the_desktop_does_not_change_the_chosen_one() {
    let desk = choosing(None, a_disk());
    remember_the_folder(desk.memory.as_ref(), &Document::opened(THE_CONTRACT));
    assert_eq!(
        desk.memory.last_open_folder(),
        Some(CONTRACTS.into()),
        "la ultima carpeta es otra"
    );

    assert_eq!(desk.root.existing_chosen_folder(), Some(DOCUMENTS.into()));
}

struct SigningEverything<'a>(&'a InMemoryFiles);

impl MassSigningSteps for SigningEverything<'_> {
    fn signed(&mut self, _document: &MassDocument) -> Result<Vec<u8>, StepFailure> {
        Ok(SIGNED.to_vec())
    }

    fn write_new(&mut self, path: &Path, bytes: &[u8]) -> Result<(), WriteRefusal> {
        self.0.write_new(path, bytes)
    }

    fn finished(&mut self, _position: usize, _total: usize, _outcome: &DocumentOutcome) {}
}

fn opened_after_signing(desk: &Desk, dropped: &[&str]) -> PathBuf {
    *crate::lock(&desk.root.dropped_for_mass_signing) = dropped.iter().map(PathBuf::from).collect();
    desk.root
        .mass_signing_with_the_dropped(&|_| Inspection::Admitted {
            previous_signatures: false,
            page_count: Some(1),
        })
        .expect("se añade");
    let (_, plan, _) = desk.root.mass_signing_begun().expect("empieza");
    let report = signed_one_by_one(&plan, &mut SigningEverything(&desk.files)).expect("firma");
    assert!(report.all_signed());
    desk.root.mass_signing_finished(&report);
    desk.root
        .mass_signing_folder_of_the_signed()
        .expect("se abre")
        .path()
        .to_path_buf()
}

#[test]
fn next_to_each_original_the_folder_that_entered_is_the_one_opened_after_signing() {
    let desk = next_to_the_original(a_disk());

    assert_eq!(
        opened_after_signing(&desk, &[CONTRACTS]),
        Path::new(CONTRACTS)
    );
}

#[test]
fn signed_beside_originals_in_several_places_the_first_signed_decides_the_folder_opened() {
    const LOOSE: &str = "/home/quien/Descargas/suelto.pdf";
    let disk = || {
        a_disk()
            .with_folder("/home/quien/Descargas")
            .with_file(LOOSE, b"%PDF-1.4\n")
    };

    assert_eq!(
        opened_after_signing(&next_to_the_original(disk()), &[LOOSE, CONTRACTS]),
        Path::new("/home/quien/Descargas")
    );
    assert_eq!(
        opened_after_signing(&next_to_the_original(disk()), &[CONTRACTS, LOOSE]),
        Path::new(CONTRACTS)
    );
}

#[test]
fn a_folder_signed_only_in_its_subfolders_opens_the_folder_that_entered() {
    let desk = next_to_the_original(
        InMemoryFiles::new()
            .with_folder(DOCUMENTS)
            .with_folder(CONTRACTS)
            .with_folder("/home/quien/Contratos/2024")
            .with_file("/home/quien/Contratos/2024/b.pdf", b"%PDF-1.4\n"),
    );

    assert_eq!(
        opened_after_signing(&desk, &[CONTRACTS]),
        Path::new(CONTRACTS)
    );
}

#[test]
fn in_the_destination_folder_the_destination_is_the_one_opened_after_signing() {
    let desk = a_desk(
        DestinationMode::InTheDestinationFolder,
        a_disk(),
        SavingDialog::closed(),
    );

    assert_eq!(
        opened_after_signing(&desk, &[CONTRACTS]),
        Path::new(DOCUMENTS)
    );
}

#[test]
fn a_mass_signing_from_the_portal_opens_the_destination() {
    let desk = next_to_the_original(a_disk().with_file(A_PORTAL_DOCUMENT, b"%PDF-1.4\n"));

    assert_eq!(
        opened_after_signing(&desk, &[A_PORTAL_DOCUMENT]),
        Path::new(DOCUMENTS)
    );
}
