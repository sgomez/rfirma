//! Guardar el PDF firmado por todos, con el adaptador HTTP de verdad contra un Drive falso, el disco de verdad y el diálogo de guardar doblado (grada B, ADR-0014).

#[allow(dead_code)]
#[path = "support/fake_drive.rs"]
mod fake_drive;
#[allow(dead_code)]
#[path = "support/round_on_drive.rs"]
mod round_on_drive;
#[path = "support/versions_by_hand.rs"]
mod versions_by_hand;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fake_drive::GOOGLE_DATE;
use rfirma_lib::crossing::Failure;
use rfirma_lib::desktop::adapters::paths::Paths;
use rfirma_lib::documents::domain::told::OpenedDocument;
use rfirma_lib::documents::ports::{DialogClues, PortalDialogs};
use rfirma_lib::Roots;
use round_on_drive::round_memory::{remembered_in, FakeKeyring};
use round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use versions_by_hand::{signed_over, ByHand};

const ORGANIZER: &str = "GIL LOPEZ MARTA";
const A_MONTH: u64 = 30 * 24 * 60 * 60;

/// El diálogo de guardar: elige ese fichero o se cierra, y apunta con qué pistas se abrió.
#[derive(Default)]
struct SavingDialog {
    chosen: Option<PathBuf>,
    asked: Mutex<Vec<DialogClues>>,
}

impl PortalDialogs for SavingDialog {
    fn pick_file(&self, _: &DialogClues) -> Result<Option<PathBuf>, String> {
        unreachable!("guardar no abre documentos")
    }

    fn pick_files(&self, _: &DialogClues) -> Result<Vec<PathBuf>, String> {
        unreachable!("guardar no abre documentos")
    }

    fn pick_folder(&self, _: &DialogClues) -> Result<Option<PathBuf>, String> {
        unreachable!("guardar no elige carpeta")
    }

    fn save_file(&self, clues: &DialogClues) -> Result<Option<PathBuf>, String> {
        self.asked.lock().unwrap().push(clues.clone());
        Ok(self.chosen.clone())
    }
}

/// Un equipo con rFirma.
struct Computer {
    home: tempfile::TempDir,
    roots: Roots,
    dialog: Arc<SavingDialog>,
}

impl Computer {
    fn on(round: &RoundOnDrive, chosen: Option<&str>) -> Self {
        let home = tempfile::tempdir().expect("hay directorio temporal");
        let dialog = Arc::new(SavingDialog {
            chosen: chosen.map(|name| home.path().join(name)),
            ..SavingDialog::default()
        });
        let mut roots = rfirma_lib::roots(Paths::under(home.path()));
        roots.rounds = rounds_on(&round.drive);
        roots.documents.portal = dialog.clone();
        roots.documents.documents_folder = home.path().to_owned();
        Self {
            home,
            roots,
            dialog,
        }
    }

    fn opens(&self, round: &RoundOnDrive) -> String {
        let opened = self.roots.rounds.open(&round.link, &ByHand);
        opened.unwrap_or_else(|error| panic!("se abre: {error}")).0
    }

    fn saves(&self, id: &str) -> Result<Option<OpenedDocument>, Failure> {
        self.roots
            .rounds
            .save_signed_by_all(id, &ByHand, &|name, pdf| {
                Ok(self.roots.documents.save_a_copy(name, pdf)?)
            })
    }

    fn proposal(&self) -> DialogClues {
        let asked = self.dialog.asked.lock().unwrap();
        asked.last().expect("se ha abierto el diálogo").clone()
    }

    fn file(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.home.path().join(name)).expect("se ha guardado")
    }
}

fn the_original() -> Vec<u8> {
    signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER)
}

fn a_round() -> RoundOnDrive {
    RoundOnDrive::of(&the_original(), ORGANIZER)
}

fn signs(round: &RoundOnDrive, signer: usize, version: &[u8]) -> Vec<u8> {
    let turn = signer - 1;
    let next = signed_over(version, "2026-03-10T09", GUESTS[turn]);
    round.reserve(turn, signer, version, 60);
    round.upload(turn, &next);
    next
}

fn everyone_signs(round: &RoundOnDrive) -> Vec<u8> {
    signs(round, 2, &signs(round, 1, &the_original()))
}

#[test]
fn everyone_saves_the_same_pdf_without_the_account_of_the_organizer_and_with_the_round_expired() {
    let round = a_round();
    let last = everyone_signs(&round);
    round.drive.set_the_clock(GOOGLE_DATE + A_MONTH);
    let before = round.drive.received().len();

    for _ in 0..=GUESTS.len() {
        let computer = Computer::on(&round, Some("el nombre que yo quiera.pdf"));
        let saved = computer
            .saves(&computer.opens(&round))
            .unwrap_or_else(|failure| panic!("se guarda: {failure:?}"))
            .expect("no se ha cerrado el diálogo");

        assert_eq!(saved.name, "el nombre que yo quiera.pdf");
        assert!(computer.file("el nombre que yo quiera.pdf") == last);
        let to_open = computer.roots.documents.bytes_of(&saved.id);
        assert!(to_open == Ok(last.clone()), "se puede abrir el PDF");
        let listed = computer.roots.documents.is_remembered(&saved.id);
        assert!(!listed, "no pasa a recientes");
    }

    for asked in &round.drive.received()[before..] {
        assert_eq!(asked.authorization, None);
    }
}

#[test]
fn a_round_of_the_list_is_saved_without_pasting_the_message_again() {
    let round = a_round();
    let mut computer = Computer::on(&round, Some("contrato.pdf"));
    let keyring = FakeKeyring::default();
    computer.roots.rounds.remembered = remembered_in(computer.home.path(), &keyring);
    computer.opens(&round);
    let last = everyone_signs(&round);
    computer.roots.rounds = rounds_on(&round.drive);
    computer.roots.rounds.remembered = remembered_in(computer.home.path(), &keyring);

    let rounds = &computer.roots.rounds;
    let id = rounds.remembered.list()[0].id.clone();
    let (id, _) = rounds
        .open_again(&id, &ByHand)
        .unwrap_or_else(|error| panic!("se abre: {error}"));

    assert!(computer.saves(&id).is_ok_and(|saved| saved.is_some()));
    assert!(computer.file("contrato.pdf") == last);
}

#[test]
fn it_is_not_saved_until_everyone_has_signed() {
    let round = a_round();
    let computer = Computer::on(&round, Some("contrato.pdf"));
    let id = computer.opens(&round);

    let with_nobody = computer.saves(&id);
    let first = signs(&round, 1, &the_original());
    let with_one = computer.saves(&id);

    for refused in [with_nobody, with_one] {
        let failure = refused.expect_err("falta alguien");
        assert_eq!(failure.situation, "roundNotSignedByAll");
    }
    assert!(computer.dialog.asked.lock().unwrap().is_empty());

    signs(&round, 2, &first);
    assert!(computer.saves(&id).is_ok(), "se vuelve a leer la ronda");
}

#[test]
fn a_last_signature_over_an_altered_document_does_not_complete_it() {
    let round = a_round();
    let first = signs(&round, 1, &the_original());
    let altered = [first.as_slice(), b"otro importe\n"].concat();
    round.reserve(1, 2, &first, 60);
    round.upload(1, &signed_over(&altered, "2026-03-10T09", GUESTS[1]));
    let computer = Computer::on(&round, Some("contrato.pdf"));

    let refused = computer.saves(&computer.opens(&round));

    let failure = refused.expect_err("la cadena no se comprueba");
    assert_eq!(failure.situation, "roundNotSignedByAll");
}

#[test]
fn what_was_read_before_is_not_enough_to_save() {
    let round = a_round();
    everyone_signs(&round);
    let computer = Computer::on(&round, Some("contrato.pdf"));
    let id = computer.opens(&round);
    round.drive.delete_everything();

    let failure = computer.saves(&id).expect_err("ya no está");

    assert_eq!(failure.situation, "roundLinkGone");
    assert!(computer.dialog.asked.lock().unwrap().is_empty());
}

#[test]
fn the_proposed_name_comes_from_the_document_and_never_chooses_the_folder() {
    for (document, proposed) in [
        (DOCUMENT, "Contrato de alquiler-firmado.pdf"),
        ("../../.config/autostart/x.desktop", "x.desktop-firmado.pdf"),
        ("/run/user/1000/doc/1e8b83b9/acta.pdf", "acta-firmado.pdf"),
    ] {
        let round = a_round();
        everyone_signs(&round);
        let mut invitation = round.invitation();
        invitation.document_name = document.to_owned();
        round.replace_the_invitation(&serde_json::to_vec(&invitation).expect("se escribe"));
        let computer = Computer::on(&round, None);

        let closed = computer.saves(&computer.opens(&round));

        assert!(closed.is_ok_and(|saved| saved.is_none()), "se ha cerrado");
        let clues = computer.proposal();
        assert_eq!(clues.filename.as_deref(), Some(proposed));
        assert_eq!(
            clues.starting_folder.as_deref(),
            Some(computer.home.path() as &Path)
        );
    }
}
